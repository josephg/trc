//! Constants that must have a value although nothing runs that names them. rustc looks for them in all that a body
//! mentions, also in branches that are never taken. Only for a crate with a constant of its own that has parameters and
//! may fail, see `strict`: other programs pay nothing.
use crate::ceval::Shown;
use crate::glob::*;
use crate::ir::*;
use crate::lex::{k, tok};
use std::collections::HashSet;

/// What a body mentions: a fn or closure, a value to drop, a vtable of a type for a `dyn` type, a constant.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Fn(u32, Ty),
    Drop(Ty),
    Table(Ty, Ty),
    Const(u32, Ty),
}
/// More of them than this no program has that ends.
const MANY: usize = 1 << 16;

/// Does the own crate have constants with parameters whose value may panic?
pub fn strict(g: &G) -> bool {
    (g.base.consts as usize..g.consts.len()).any(|c| {
        g.consts[c].np != 0 && g.consts[c].kind == 0 && !g.in_lib(g.consts[c].module) && may_fail(g, g.consts[c].tok)
    })
}
/// Is there a macro or arithmetic in the value of the constant with its type at `p`?
fn may_fail(g: &G, mut p: u32) -> bool {
    let mut value = false;
    loop {
        match g.tok(p) & 63 {
            k::EOF | k::SEMI => return false,
            k::EQ => value = true,
            k::BANG | k::MINUS | k::PLUS | k::STAR | k::SLASH | k::PCT | k::SHL if value => return true,
            _ => {}
        }
        p += 1;
    }
}
/// All that a finished body mentions, except where no branch at all leads; or only what those do that are never taken.
pub fn items(g: &G, b: &Ir, dead: bool, out: &mut Vec<Item>) {
    let (mut on, ty) = (!dead, |t: Ty| res(g, b.ltres, t));
    for i in b.insts {
        match i.op {
            op::LABEL => on = !dead,
            op::NOP if i.x == DEADB => on = true,
            op::NOP if i.x == DEADD && on => out.push(Item::Drop(ty(i.ty))),
            op::JMP | op::RET | op::RETG | op::TRAP => on = false,
            _ if !on => {}
            op::ACONST | op::ACADDR => out.push(Item::Const(i.a, ty(i.b))),
            op::FNADDR if i.a == 0 => match g.tys[ty(i.b) as usize] {
                Tk::FnDef(f, a) => out.push(Item::Fn(f, a)),
                Tk::Closure(c, a) => out.push(Item::Fn(CLOF | c, a)),
                _ => {}
            },
            op::FNADDR if i.a == 1 => {
                let (t, o) = g.pair(ty(i.b));
                out.push(Item::Table(t, o));
            }
            op::DROP => out.push(Item::Drop(ty(i.ty))),
            op::CALL | op::CALLG if b.extra[i.b as usize] & (CCALL | SIMDC) == 0 => {
                if i.a & GENF == 0 {
                    out.push(Item::Fn(i.a, t::UNIT));
                    continue;
                }
                let (f, s, n) = b.gcalls[(i.a & !GENF) as usize];
                out.push(Item::Fn(
                    f,
                    if n == TUPLE {
                        ty(s)
                    } else {
                        let l: Vec<Ty> = b.gargs[s as usize..(s + n) as usize].iter().map(|t| ty(*t)).collect();
                        g.intern_tuple(&l)
                    },
                ));
            }
            _ => {}
        }
    }
}
/// Evaluates the constants that stand in a body without parameters which gets no code: they are errors all the same,
/// unlike those of the fns that it calls.
pub fn values(g: &G, b: &Ir) {
    for i in b.insts {
        if matches!(i.op, op::ACONST | op::ACADDR) {
            crate::ceval::inst(g, i.a, res(g, b.ltres, i.b));
        }
    }
}
/// Notes what the branches of a body mention that are never taken.
#[cold]
pub fn note(g: &G, b: &Ir) {
    let mut l = vec![];
    items(g, b, true, &mut l);
    g.said.lock().unwrap().extend(l);
}

/// Does a branch of `b`, an instance of `raw`, the body of generic fn `f`, that is never taken call `f` for other
/// types, and that again, without an end?
#[cold]
pub fn endless(g: &G, raw: &Kept, b: &Ir, f: u32) {
    let next = |b: &Ir, out: &mut Vec<Ty>| {
        let mut on = false;
        for i in b.insts {
            match i.op {
                op::NOP if i.x == DEADB => on = true,
                op::LABEL | op::JMP | op::RET | op::RETG | op::TRAP => on = false,
                op::CALL | op::CALLG if on && i.a & GENF != 0 => {
                    let c = b.gcalls[(i.a & !GENF) as usize];
                    if c.0 == f && c.2 == TUPLE {
                        out.push(res(g, b.ltres, c.1));
                    }
                }
                _ => {}
            }
        }
    };
    let (mut l, mut seen, mut n) = (vec![], HashSet::new(), 0);
    next(b, &mut l);
    while let Some(a) = l.pop() {
        if !seen.insert(a) {
            continue;
        }
        n += 1;
        if n > g.limits().max(128) {
            fail(own_call(g, f), "reached the recursion limit while instantiating a generic function");
        }
        next(&raw.instance(g, a, &mut Own::default()), &mut l);
    }
}

/// Where generic fn `f` calls itself by its name, else where it is.
fn own_call(g: &G, f: u32) -> u32 {
    if f & CLOF != 0 {
        return g.ftok(f);
    }
    let fun = &g.fns[f as usize];
    let called = |q: u32| g.tok(q) == tok(k::IDENT, fun.name) && matches!(g.tok(q + 1) & 63, k::LP | k::PATH);
    (fun.body..fun.body + (g.tok(fun.body) >> 6))
        .find(|q| called(*q))
        .unwrap_or(fun.sig)
}

struct Walk {
    g: &'static G,
    fx: Option<crate::fx::Fx<'static>>,
    seen: HashSet<Item>,
    todo: Vec<Item>,
    objs: HashSet<u32>,
    errs: Vec<CompileError>,
}
/// Evaluates every constant that is mentioned by what the program needs. The errors.
#[cold]
pub fn walk(g: &'static G, lib: bool) -> Vec<CompileError> {
    let l = std::mem::take(&mut *g.said.lock().unwrap());
    if l.is_empty() {
        return vec![];
    }
    let _shown = Shown(show(true));
    let r = from(g, l);
    // Does the program need the fn where that is?
    if r.is_empty() || lib || *g.main == NONE {
        r
    } else {
        from(g, vec![Item::Fn(*g.main, t::UNIT)])
    }
}
/// The first error of what `main` and the exported fns of the crate need, whether code for it is left or not.
#[cold]
pub fn main(g: &'static G) -> Option<CompileError> {
    let _shown = Shown(show(true));
    let mut l: Vec<Item> = g
        .exports
        .lock()
        .unwrap()
        .iter()
        .filter(|x| x.0 & crate::attr::OWN == 0 && x.0 >= g.base.fns && g.fns[x.0 as usize].body != 0)
        .map(|x| Item::Fn(x.0, t::UNIT))
        .collect();
    l.push(Item::Fn(*g.main, t::UNIT));
    from(g, l).into_iter().next()
}
fn from(g: &'static G, todo: Vec<Item>) -> Vec<CompileError> {
    let mut w = Walk { g, fx: None, seen: HashSet::new(), todo, objs: HashSet::new(), errs: vec![] };
    while let Some(i) = w.todo.pop() {
        if w.seen.len() > MANY {
            break;
        }
        if !w.seen.insert(i) {
            continue;
        }
        crate::ceval::ran();
        // Only what a constant says is an error here: all else is found where code is made.
        if let Err(mut e) = guard(|| w.visit(i)) {
            w.fx = None;
            if matches!(i, Item::Const(..)) && crate::ceval::ran() {
                g.blame(&mut e);
                w.errs.push(e);
            }
        }
    }
    w.errs
}
impl Walk {
    fn visit(&mut self, i: Item) {
        let g = self.g;
        match i {
            Item::Fn(f, a) => self.fun(f, a),
            Item::Drop(t) => {
                if !g.needs_drop(t) {
                    return;
                }
                if let Some(a) = g.adt(t).filter(|a| a.drop != 0) {
                    let f = di(g.iitems[g.timpls[a.drop as usize - 1].items as usize]) as u32;
                    if g.fns[f as usize].np == 0 {
                        self.todo.push(Item::Fn(f, t::UNIT));
                    } else if let Some(s) = g.select(DROP, t, 0) {
                        self.todo.push(Item::Fn(f, s.iargs));
                    }
                }
                if let Tk::Array(e, _) | Tk::Slice(e) = g.tys[t as usize] {
                    self.todo.push(Item::Drop(e));
                }
                if g.is_box(t) {
                    self.todo.push(Item::Drop(g.boxed(t)));
                }
                for x in g.drop_fields(t) {
                    self.todo.push(Item::Drop(x.2));
                }
            }
            Item::Table(t, o) => {
                let (t, o) = g.unsized_end(t, o);
                self.todo.push(Item::Drop(t));
                match g.tys[t as usize] {
                    Tk::Closure(c, a) => return self.todo.push(Item::Fn(CLOF | c, a)),
                    Tk::FnDef(f, a) => return self.todo.push(Item::Fn(f, a)),
                    _ => {}
                }
                if let Some(b) = if g.is_dyn(o) { g.dyn_ref(o, o) } else { None } {
                    self.table(t, b);
                }
            }
            Item::Const(c, a) => {
                let k = crate::ceval::inst(g, c, a);
                let o = g.kinsts[k as usize].obj;
                if o != 0 {
                    self.object(o);
                }
            }
        }
    }
    fn table(&mut self, t: Ty, b: Bound) {
        let g = self.g;
        for s in g.slots(b) {
            match s {
                crate::fx::object::Slot::Fn(f, args) => {
                    let tr = g.fns[f as usize].tr - 1;
                    let l = g.trargs(tr, &args);
                    let a = g.on_self(t, &l[1..]);
                    self.todo.push(Item::Fn(
                        f,
                        if g.traits[tr as usize].np == 1 {
                            g.intern_tuple(&[a])
                        } else {
                            a
                        },
                    ));
                }
                crate::fx::object::Slot::Up(b) => self.table(t, b),
                _ => {}
            }
        }
    }
    /// The fns that the value of a constant has pointers to.
    fn object(&mut self, o: u32) {
        let g = self.g;
        if o < g.base.objs || !self.objs.insert(o) {
            return;
        }
        let code = g.fnobjs.lock().unwrap().0.iter().find(|x| x.0 == o).map(|x| x.1);
        if let Some(c) = code {
            match c.as_instance().map(|i| g.insts[i as usize]) {
                Some(x) if x.f < NBF => self.made(x.f, x.args),
                Some(x) => self.todo.push(Item::Fn(x.f, x.args)),
                None => self.todo.push(Item::Fn(c.bits(), t::UNIT)),
            }
            return;
        }
        let l: Vec<u32> = unsafe { &*g.objs[o as usize] }.relocs.iter().map(|r| r.1).collect();
        for o in l {
            self.object(o);
        }
    }
    /// Is something of the program in this type, so that a fn of a library with it may name constants of the program?
    fn own(&self, t: Ty) -> bool {
        let g = self.g;
        match g.tys[(t & BASE) as usize] {
            Tk::Struct(a) | Tk::Enum(a) => a >= g.base.adts,
            Tk::App(a, s, n) => a >= g.base.adts || g.tylist.slice(s as usize, n as usize).iter().any(|t| self.own(*t)),
            Tk::Tuple(s, n) => g.tylist.slice(s as usize, n as usize).iter().any(|t| self.own(*t)),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.own(e),
            Tk::FnDef(f, a) => f >= g.base.fns || self.own(a),
            Tk::Closure(c, a) => c >= g.base.clos || self.own(a),
            _ => false,
        }
    }
    /// What a fn does that the compiler makes, given what `Instance::args` of it is: often a type, not a list of them.
    fn made(&mut self, f: u32, a: Ty) {
        let g = self.g;
        match f {
            FCLONE => self.cloned(a),
            FDROP | FMOVED => self.todo.push(Item::Drop(a)),
            FCALL | FCALLM | FSPREAD => {
                let mut t = g.tuple_of(a)[0];
                while mods(t) != 0 {
                    t = g.deref(t).1;
                }
                match g.tys[t as usize] {
                    Tk::Closure(c, a) => self.todo.push(Item::Fn(CLOF | c, a)),
                    Tk::FnDef(h, a) => self.todo.push(Item::Fn(h, a)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    /// A clone of a tuple, an array or a closure, which no source has, clones the parts.
    fn cloned(&mut self, t: Ty) {
        let g = self.g;
        if g.flat(t) {
            return;
        }
        let parts = match g.tys[t as usize] {
            Tk::Array(e, _) => vec![e],
            _ => g.clone_fields(t).iter().map(|field| field.2).collect(),
        };
        for part in parts {
            self.todo.push(Item::Fn(FCLONE, g.intern_tuple(&[part])));
        }
    }
    fn fun(&mut self, f: u32, a: Ty) {
        let g = self.g;
        if f & CLOF == 0 && f < NBF && f != FCLONE {
            if a != t::UNIT {
                self.made(f, a);
            }
            return;
        }
        if f & CLOF == 0 && g.fns[f as usize].np != 0 && g.fns[f as usize].of_trait().is_some() {
            if g.fn_virt(f, a) {
                return;
            }
            let (m, l) = g.resolved(f, a);
            let l = if l == NONE { t::UNIT } else { l };
            if m < NBF {
                return self.made(m, l);
            }
            if (m, l) != (f, a) {
                return self.todo.push(Item::Fn(m, l));
            }
        }
        let of = if f & CLOF != 0 {
            g.clos[(f & !CLOF) as usize].own
        } else {
            f
        };
        if of != NOWN && of < g.base.fns && !self.own(a) {
            return;
        }
        if f & CLOF == 0 && g.fns[f as usize].body == 0 {
            return;
        }
        let b = if f & CLOF != 0 {
            g.clo_ir(f & !CLOF, &mut self.fx)
        } else {
            crate::instances::dep_body(g, f, self.fx.get_or_insert_with(|| crate::fx::Fx::new(g)))
        };
        if b.is_null() {
            return;
        }
        let mut own = Own::default();
        items(
            g,
            &unsafe { &*b }.instance(g, if a == t::UNIT { g.intern_tuple(&[]) } else { a }, &mut own),
            false,
            &mut self.todo,
        );
    }
}
