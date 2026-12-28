//! TRIAL (core-review), thrown away: bodies read by the lab's one-pass reader, its places turned into addresses.
use super::*;
use crate::places::pn;
use common::code::{self as lc, Op as LOp, View};
use common::types as lt;
use common::world as lw;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

thread_local! {
    pub static OFF: Cell<bool> = const { Cell::new(false) };
    pub static LAB: Cell<usize> = const { Cell::new(0) };
    pub static STRICT: Cell<bool> = const { Cell::new(false) };
}
static WORLD: OnceLock<Option<lw::World>> = OnceLock::new();
fn world() -> Option<&'static lw::World> {
    WORLD
        .get_or_init(|| {
            let p = std::env::var("SLICE").ok()?;
            let text = std::fs::read_to_string(&p).ok()?;
            match lw::World::of(&text) {
                Ok(w) => Some(w),
                Err(e) => {
                    eprintln!("SLICE world: {e}");
                    None
                }
            }
        })
        .as_ref()
}
pub fn wanted(fx: &Fx, f: FnId) -> bool {
    !OFF.get() && std::env::var_os("SLICE_OLD").is_none() && f >= fx.g.base.fns && !fx.g.fns[f].derived() && world().is_some() && {
        let m = fx.g.fns[f].module;
        m == fx.g.root.peek() && fx.g.name(fx.g.fns[f].name) != "log"
    }
}
pub fn missing(fx: &Fx, f: FnId, what: String) {
    eprintln!("SLICE missing {}: {what}", fx.g.name(fx.g.fns[f].name));
}
pub fn done(fx: &mut Fx, f: FnId) {
    fx.need_safe = false;
    STRICT.set(true);
    fx.finish();
    STRICT.set(false);
    fx.need_safe = false;
    say(fx, f, "took");
}
pub fn say(fx: &Fx, f: FnId, what: &str) {
    if std::env::var_os("SLICE").is_some() && f >= fx.g.base.fns {
        eprintln!("SLICE {what} {} lab {} insts {} locals {}", fx.g.name(fx.g.fns[f].name), LAB.get(), fx.b.insts.len(), fx.b.locals.len());
    }
}
type Res<T> = Result<T, String>;
fn no<T>(what: impl Into<String>) -> Res<T> {
    Err(what.into())
}

#[derive(Clone, Copy)]
enum Home {
    None,
    Reg(u32, Ty),
    Mem(Ref, u32, Ty),
}
#[derive(Clone, Copy)]
struct Loop {
    head: u32,
    from: usize,
    to: usize,
}
struct Of<'a> {
    w: &'static lw::World,
    code: &'a lc::Code,
    fun: &'a lc::FnCode,
    tys: HashMap<lt::Ty, Ty>,
    /// The instructions in the order in which they run, and where each is in that.
    ex: Vec<u32>,
    pos: HashMap<u32, usize>,
    homes: Vec<Home>,
    in_mem: Vec<bool>,
    vals: HashMap<u32, E>,
    /// Labels of the lab, as ours.
    labels: Vec<u32>,
    variants: HashMap<u32, lc::PlaceId>,
}
/// The type or trait that it belongs to, the trait of its impl, its name.
type Name = (String, String, String);
fn head(s: &str) -> String {
    s.trim_start_matches("&mut ").split('<').next().unwrap().to_string()
}
fn lab_name(w: &lw::World, f: lw::FnId) -> Option<Name> {
    let x = w.func(f);
    let none = common::types::OwnTypes::default();
    let show = |t| head(&lt::TypesOf { world: w, own: &none }.show(t, &|_| String::new()));
    let (me, tr) = match x.container {
        lw::Container::None => Default::default(),
        lw::Container::Impl(i) => {
            let i = w.impl_(i);
            (show(i.self_ty), i.of.map_or(String::new(), |t| w.text(w.trait_(t.0).name).to_string()))
        }
        lw::Container::Trait(t) => (String::new(), w.text(w.trait_(t).name).to_string()),
        _ => return None,
    };
    Some((me, tr, w.text(x.name).to_string()))
}
fn our_name(g: &G, f: FnId) -> Option<Name> {
    let x = &g.fns[f];
    let tr = |t: TraitId| g.name(g.traits[t].name).to_string();
    let (me, tr) = if let Some(t) = x.home.as_trait() {
        (String::new(), tr(t))
    } else if x.home.is_impl() {
        (head(&g.tyname(x.self_ty)), tr(g.timpls[x.home.expect_impl()].tr))
    } else if x.self_ty == Ty::NONE {
        Default::default()
    } else {
        (head(&g.tyname(x.self_ty)), String::new())
    };
    Some((me, tr, g.name(x.name).to_string()))
}
impl<'g> Fx<'g> {
    pub fn s_slice(&mut self, f: FnId, ptys: &[Ty], pls: &[V]) -> Res<()> {
        use onepass::OnePass;
        use common::lab::Lab as _;
        let g = self.g;
        let w = world().unwrap();
        let Some(name) = our_name(g, f) else { return no("name") };
        let Some(lf) = w.all_fns().find(|x| w.func(*x).body.is_some() && lab_name(w, *x).as_ref() == Some(&name)) else {
            return no("not in the lab");
        };
        let lab = OnePass { tree: true };
        let mut worker = lab.worker(w);
        let checked = lab.check(&mut worker, w, w.func(lf).body.unwrap(), None);
        LAB.set(checked.code.as_ref().map_or(0, |c| c.fns[0].insts.len()));
        let Some(code) = &checked.code else { return no(format!("errors {:?}", checked.errors)) };
        if code.fns.len() != 1 {
            return no("closure");
        }
        let fun = &code.fns[0];
        let n = fun.insts.len() as u32;
        let ex: Vec<u32> =
            if fun.order.is_empty() { (0..n).collect() } else { fun.order.iter().flat_map(|r| r.0..r.1).collect() };
        let pos: HashMap<u32, usize> = ex.iter().enumerate().map(|(p, i)| (*i, p)).collect();
        let mut o = Of {
            w,
            code,
            fun,
            tys: HashMap::new(),
            homes: vec![Home::None; code.locals.len()],
            in_mem: vec![false; code.locals.len()],
            vals: HashMap::new(),
            labels: vec![],
            variants: HashMap::new(),
            ex,
            pos,
        };
        (self.dr, self.unw) = (false, false);
        self.b.labels.push(Lab { refs: 0, alias: 0 });
        self.slice1(&mut o, ptys, pls)
    }
    fn lty(&self, o: &mut Of, t: lt::Ty) -> Res<Ty> {
        if let Some(t) = o.tys.get(&t) {
            return Ok(*t);
        }
        let g = self.g;
        let tys = lt::TypesOf { world: o.w, own: &o.code.types };
        use lt::{IntTy::*, TyKind as K};
        let r = match tys.kind(t) {
            K::Bool => t::BOOL,
            K::Char => t::CHAR,
            K::Str => t::STR,
            K::Never => t::NEVER,
            K::Int(i) => match i {
                I8 => t::I8,
                I16 => t::I8.nth(1),
                I32 => t::I8.nth(2),
                I64 => t::I64,
                Isize => t::ISIZE,
                U8 => t::U8,
                U16 => t::U8.nth(1),
                U32 => t::U8.nth(2),
                U64 => t::U64,
                Usize => t::USIZE,
            },
            K::Tuple(l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                if l.is_empty() { t::UNIT } else { g.intern_tuple(&l) }
            }
            K::Array(of, n) => g.intern(Tk::Array(self.lty(o, of)?, Len::of(n as u32))),
            K::Slice(of) => g.intern(Tk::Slice(self.lty(o, of)?)),
            K::Ref { mutable, to } => self.lty(o, to)?.with_pointer(if mutable { MUTREF } else { REF }),
            K::Adt(a, l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                let name = o.w.text(o.w.adt(a).name);
                let own = g.syms.find(name).map(|s| g.names.get(g.root.peek(), s).ty);
                let id = match own.filter(|x| dk(*x) == d::TYPE).and_then(|x| (1..g.adts.len()).map(|i| AdtId::at(i as u32)).find(|i| g.adts[*i].ty == x.ty())) {
                    Some(d) => d,
                    None => {
                        let mut found = None;
                        for i in 1..g.adts.len() {
                            let i = AdtId::at(i as u32);
                            if g.name(g.adts[i].name) == name && g.in_lib(g.adts[i].module) {
                                found = Some(i);
                                break;
                            }
                        }
                        match found {
                            Some(x) if matches!(name, "Option" | "Result" | "String") => x,
                            _ => return no(format!("type {name}")),
                        }
                    }
                };
                if l.is_empty() { g.adts[id].ty } else { g.intern_app(id, &l) }
            }
            K::Param(n) => Ty::param(n),
            K::FnDef(..) => return no("type of a fn"),
            _ => return no("type"),
        };
        o.tys.insert(t, r);
        Ok(r)
    }
    fn slice1(&mut self, o: &mut Of, ptys: &[Ty], pls: &[V]) -> Res<()> {
        let (code, fun) = (o.code, o.fun);
        // Which locals have to be in memory.
        for (n, l) in code.locals.iter().enumerate() {
            let ty = self.lty(o, l.ty)?;
            o.in_mem[n] = !matches!(self.cls(ty), Cls::Scalar | Cls::Fat | Cls::Unit);
        }
        for i in &fun.insts {
            if i.op == LOp::Borrow {
                let p = code.places[i.a as usize];
                let through = code.projs[p.from as usize..][..p.len as usize].contains(&lc::Proj::Deref);
                if !through {
                    o.in_mem[p.local.index()] = true;
                }
            }
        }
        // Loops, from the jumps that lead back.
        let mut loops: Vec<Loop> = vec![];
        for (p, i) in o.ex.iter().enumerate() {
            let x = fun.insts[*i as usize];
            let mut to = vec![];
            match x.op {
                LOp::Jump => to.push(x.a),
                LOp::Unless | LOp::Exit => to.push(x.b),
                LOp::Switch => to.extend(code.cases[x.b as usize..][..x.n as usize].iter().map(|c| c.1.0)),
                _ => {}
            }
            for l in to {
                let at = o.pos[&fun.labels[l as usize].at];
                if at <= p {
                    match loops.iter_mut().find(|l| l.from == at) {
                        Some(k) if k.head != l => return no("two labels at the head of a loop"),
                        Some(l) => l.to = l.to.max(p + 1),
                        None => loops.push(Loop { head: l, from: at, to: p + 1 }),
                    }
                }
            }
        }
        loops.sort_by_key(|l| (l.from, usize::MAX - l.to));
        // Where each local begins: where it is first named, but outside of loops that not all its uses are in.
        let mut spans: Vec<Option<(usize, usize)>> = vec![None; code.locals.len()];
        for (p, i) in o.ex.iter().enumerate() {
            self.each_place(o, fun.insts[*i as usize], &mut |l| {
                let s = spans[l].get_or_insert((p, p));
                s.1 = p;
            });
        }
        let mut begins: HashMap<usize, Vec<usize>> = HashMap::new();
        for (l, s) in spans.iter().enumerate() {
            let Some((a, b)) = *s else { continue };
            let from = loops.iter().find(|x| x.from <= a && a < x.to && b >= x.to).map_or(a, |x| x.from);
            begins.entry(from).or_default().push(l);
        }
        // Parameters.
        for n in 0..fun.params as usize {
            let ty = self.lty(o, code.locals[n].ty)?;
            if ty != ptys[n] {
                return no(format!("parameter {n}: {} and {}", self.tn(ty), self.tn(ptys[n])));
            }
            o.homes[n] = match pls[n] {
                V::Unit => Home::Reg(0, ty),
                V::Var(l) if !o.in_mem[n] => Home::Reg(l, ty),
                V::L(p, x) if o.in_mem[n] => Home::Mem(p, x, ty),
                v => {
                    let d = self.memlocal(ty);
                    self.put(d, E::new(ty, v));
                    Home::Mem(d.p, d.off, ty)
                }
            };
        }
        o.labels = fun.labels.iter().map(|_| self.label()).collect();
        let mut open: Vec<(usize, u32)> = vec![];
        for p in 0..o.ex.len() {
            let i = o.ex[p];
            while open.last().is_some_and(|l| l.0 == p) {
                self.end_loop(&mut open, o);
            }
            for l in begins.remove(&p).unwrap_or_default() {
                self.begin_local(o, l)?;
            }
            for l in loops.iter().filter(|l| l.from == p) {
                if self.dead {
                    // Reached only from behind: code that is written out of order, no loop.
                    let from_front = fun.labels.iter().enumerate().any(|(n, x)| x.at == i && self.b.labels[o.labels[n] as usize].refs > 0);
                    if !from_front {
                        return no("a jump back that is no loop");
                    }
                }
                let id = self.b.loops.len() as u32;
                let at = self.pos();
                self.b.loops.push(LoopRange { start: at, end: 0, calls: 0 });
                self.loopstack.push(id);
                let head = l.head;
                self.b.labels[o.labels[head as usize] as usize].refs += 1;
                open.push((l.to, head));
            }
            for (n, l) in fun.labels.iter().enumerate() {
                if l.at == i {
                    self.bind(o.labels[n]);
                }
            }
            if self.dead {
                continue;
            }
            self.s_inst(o, i, p)?;
        }
        while !open.is_empty() {
            self.end_loop(&mut open, o);
        }
        if !self.dead {
            return no("no end");
        }
        Ok(())
    }
    fn end_loop(&mut self, open: &mut Vec<(usize, u32)>, o: &Of) {
        let (_, head) = open.pop().unwrap();
        self.b.labels[o.labels[head as usize] as usize].refs -= 1;
        let id = self.loopstack.pop().unwrap() as usize;
        self.b.loops[id].end = self.pos();
        self.b.loops[id].calls = self.b.ncalls;
    }
    /// Tells the local of each place that `i` names.
    fn each_place(&self, o: &Of, i: lc::Inst, f: &mut dyn FnMut(usize)) {
        fn operand(c: &lc::Code, x: u32, f: &mut dyn FnMut(usize)) {
            if let View::Copy(p) | View::Move(p) = lc::Operand::of_bits(x).view() {
                place(c, p.0, f);
            }
        }
        fn place(c: &lc::Code, p: u32, f: &mut dyn FnMut(usize)) {
            let p = c.places[p as usize];
            f(p.local.index());
            for x in &c.projs[p.from as usize..][..p.len as usize] {
                if let lc::Proj::Index(x) = x {
                    operand(c, x.bits(), f);
                }
            }
        }
        fn drops(o: &Of, mut from: u32, f: &mut dyn FnMut(usize)) {
            while from != 0 {
                let n = o.fun.drops[from as usize - 1];
                place(o.code, n.place.0, f);
                from = n.next.map_or(0, |n| n.0 + 1);
            }
        }
        let c = o.code;
        let mut list = |a: u32, n: u32, f: &mut dyn FnMut(usize)| {
            c.lists[a as usize..][..n as usize].iter().for_each(|x| operand(c, x.bits(), f))
        };
        match i.op {
            LOp::Use | LOp::Un | LOp::Cast | LOp::Coerce | LOp::Repeat | LOp::Unless | LOp::Switch => {
                operand(c, i.a, f)
            }
            LOp::Return => {
                operand(c, i.a, f);
                drops(o, i.b, f)
            }
            LOp::Bin => {
                operand(c, i.a, f);
                operand(c, i.b, f)
            }
            LOp::Borrow | LOp::Variant | LOp::Len | LOp::Drop => place(c, i.a, f),
            LOp::Bounds | LOp::Store => {
                place(c, i.a, f);
                operand(c, i.b, f)
            }
            LOp::Join => {
                place(c, c.joins[i.a as usize].place.0, f);
                operand(c, i.b, f)
            }
            LOp::Exit => drops(o, i.a, f),
            LOp::Make => list(i.a, i.b, f),
            LOp::Call => list(i.a, i.n as u32, f),
            _ => {}
        }
    }
    fn begin_local(&mut self, o: &mut Of, l: usize) -> Res<()> {
        if !matches!(o.homes[l], Home::None) {
            return Ok(());
        }
        let ty = self.lty(o, o.code.locals[l].ty)?;
        o.homes[l] = if o.in_mem[l] {
            Home::Mem(self.memlocal(ty).p, 0, ty)
        } else {
            match self.cls(ty) {
                Cls::Fat => {
                    let l = self.newlocal(t::USIZE, 0);
                    self.newlocal(t::USIZE, 0);
                    Home::Reg(l, ty)
                }
                Cls::Unit => Home::Reg(0, ty),
                _ => Home::Reg(self.newlocal(ty, 0), ty),
            }
        };
        Ok(())
    }
    /// The place, as `L`, `Var` or, without a size, `F`.
    fn place_of(&mut self, o: &mut Of, p: lc::PlaceId) -> Res<E> {
        let place = o.code.places[p.index()];
        let mut e = match o.homes[place.local.index()] {
            Home::None => return no("a local that does not begin"),
            Home::Reg(l, ty) => E::new(ty, if self.cls(ty) == Cls::Unit { V::Unit } else { V::Var(l) }),
            Home::Mem(p, x, ty) => E::new(ty, V::L(p, x)),
        };
        let g = self.g;
        for x in &o.code.projs[place.from as usize..][..place.len as usize] {
            match *x {
                lc::Proj::Deref => {
                    if mods(e.ty()) == 0 {
                        return no("* of a box");
                    }
                    let to = g.deref(e.ty()).1;
                    e = match self.pre0::<false>(e).v() {
                        V::S(p) => E::new(to, V::L(p, 0)),
                        V::F(p, n) => E::new(to, V::F(p, n)),
                        _ => return no("*"),
                    };
                }
                lc::Proj::Field { variant, field } => {
                    let V::L(p, off) = e.v() else { return no("field of what is in no memory") };
                    let ty = e.ty();
                    e = if !self.conc(ty) {
                        let (n, fty) = if matches!(g.itself(ty), Some(Tk::Tuple(..))) {
                            (field, g.tuple_of(ty)[field as usize])
                        } else {
                            let a = g.adt(ty).ok_or("field")?;
                            let first = if a.is_enum() { g.variants[a.variants.nth(variant)].fields } else { a.fields };
                            let n = first.nth(field).bits();
                            (n, g.all_fields(ty).into_iter().find(|x| x.1 == n).ok_or("no such field")?.2)
                        };
                        let q = self.addr(p, off);
                        E::new(fty, V::L(self.e1(op::FIELD, ty, q, n), 0))
                    } else if matches!(g.itself(ty), Some(Tk::Tuple(..))) {
                        E::new(g.tuple_of(ty)[field as usize], V::L(p, off + g.field_off(ty, field) as u32))
                    } else {
                        let a = g.adt(ty).ok_or("field")?;
                        let first = if a.is_enum() { g.variants[a.variants.nth(variant)].fields } else { a.fields };
                        let fi = first.nth(field);
                        g.layout(ty);
                        let fty = g.all_fields(ty).into_iter().find(|x| x.1 == fi.bits()).ok_or("no such field")?.2;
                        E::new(fty, V::L(p, off + g.field_off(ty, fi.bits()) as u32))
                    };
                }
                lc::Proj::Index(i) => {
                    let i = self.s_operand(o, i)?;
                    let i = self.s(i);
                    let (el, p, off) = match (g.itself(e.ty()), e.v()) {
                        (Some(Tk::Array(el, _)), V::L(p, off)) => (el, p, off),
                        (Some(Tk::Slice(el)), V::F(p, _)) => (el, p, 0),
                        _ => return no("index"),
                    };
                    let p = self.e2(op::ELEM, el, p, i);
                    e = E::new(el, V::L(p, off));
                }
                _ => return no("pattern of a slice"),
            }
        }
        Ok(e)
    }
    fn constant(&mut self, o: &mut Of, c: lc::ConstIx) -> Res<E> {
        let (ty, what) = &o.code.consts[c.index()];
        let ty = self.lty(o, *ty)?;
        Ok(match what {
            lc::Const::Int(n) => E::new(ty, V::S(self.imm(*n as i64))),
            lc::Const::Empty => match self.cls(ty) {
                Cls::Unit => E::new(ty, V::Unit),
                _ => {
                    let d = self.memlocal(ty);
                    E::new(ty, V::M(d.p, 0))
                }
            },
            lc::Const::Tree { variant, parts } => {
                let l: Vec<E> = parts.iter().map(|c| self.constant(o, *c)).collect::<Res<_>>()?;
                return self.s_made(ty, *variant, &l);
            }
            lc::Const::Str(_) => return no("text"),
            lc::Const::Item(_) => return no("const item"),
            lc::Const::Ref(_) => return no("reference to a constant"),
        })
    }
    fn s_made(&mut self, ty: Ty, variant: u32, l: &[E]) -> Res<E> {
        let g = self.g;
        if self.cls(ty) == Cls::Unit {
            return Ok(E::new(ty, V::Unit));
        }
        if self.cls(ty) == Cls::Scalar {
            let a = g.adt(ty).ok_or("make")?;
            return Ok(E::new(ty, V::S(self.imm(g.disc(a.variants.nth(variant))))));
        }
        let d = self.memlocal(ty);
        let conc = self.conc(ty);
        if conc {
            g.layout(ty);
        }
        for (n, e) in l.iter().enumerate() {
            if !conc {
                let n = match g.itself(ty) {
                    Some(Tk::Array(el, _)) => {
                        let i = self.imm(n as i64);
                        let p = self.e2(op::ELEM, el, d.p, i);
                        self.put(Dst { p, off: 0 }, *e);
                        continue;
                    }
                    Some(Tk::Tuple(..)) => n as u32,
                    _ => {
                        let a = g.adt(ty).ok_or("make")?;
                        let first = if a.is_enum() { g.variants[a.variants.nth(variant)].fields } else { a.fields };
                        first.nth(n as u32).bits()
                    }
                };
                let p = self.e1(op::FIELD, ty, d.p, n);
                self.put(Dst { p, off: 0 }, *e);
                continue;
            }
            let off = match g.itself(ty) {
                Some(Tk::Tuple(..) | Tk::Array(..)) => g.field_off(ty, n as u32),
                _ => {
                    let a = g.adt(ty).ok_or("make")?;
                    let first = if a.is_enum() { g.variants[a.variants.nth(variant)].fields } else { a.fields };
                    g.field_off(ty, first.nth(n as u32).bits())
                }
            };
            self.put(Dst { p: d.p, off: off as u32 }, *e);
        }
        if let Some(a) = g.adt(ty).filter(|a| a.is_enum()) {
            self.tag(Def::new(d::VARIANT, a.variants.nth(variant).bits()), d, ty);
        }
        Ok(E::new(ty, V::M(d.p, 0)))
    }
    /// The drops of a chain, from `from` to where `to` stands in it.
    fn s_chain(&mut self, o: &mut Of, mut from: u32, to: u32) -> Res<()> {
        while from != to {
            if from == 0 {
                return no("a chain that does not get there");
            }
            let n = o.fun.drops[from as usize - 1];
            self.one_drop(o, n.place, n.state)?;
            from = n.next.map_or(0, |n| n.0 + 1);
        }
        Ok(())
    }
    fn one_drop(&mut self, o: &mut Of, p: lc::PlaceId, state: lc::DropState) -> Res<()> {
        match state {
            lc::DropState::Empty => {}
            lc::DropState::Full => {
                let e = self.place_of(o, p)?;
                if self.nd(e.ty()) {
                    let V::L(p, off) = e.v() else { return no("drop of what is in no memory") };
                    self.drop_at(e.ty(), p, off, NONE, Mode::NONE);
                }
            }
            lc::DropState::Flag => return no("drop flag"),
            lc::DropState::Parts => return no("drop of parts"),
        }
        Ok(())
    }
    /// Reads it now or as late as the instruction that uses it: the lab promises that nothing is between.
    fn s_operand(&mut self, o: &mut Of, x: lc::Operand) -> Res<E> {
        match x.view() {
            View::Value(n) => {
                if o.variants.contains_key(&n) {
                    return no("the number of a variant as a value");
                }
                o.vals.get(&n).copied().ok_or("a value that is not there".into())
            }
            View::Copy(p) | View::Move(p) => {
                let e = self.place_of(o, p)?;
                Ok(self.pre0::<false>(e))
            }
            View::Const(c) => self.constant(o, c),
        }
    }
    fn write(&mut self, o: &mut Of, p: lc::PlaceId, e: E) -> Res<()> {
        let to = self.place_of(o, p)?;
        match to.v() {
            V::Unit => {}
            V::L(p, off) => self.put(Dst { p, off }, e),
            V::Var(l) => match self.rv(e).v() {
                V::S(r) => self.set(l, r),
                V::F(a, b) => {
                    self.set(l, a);
                    self.set(l + 1, b);
                }
                _ => return no("what is written to a register"),
            },
            _ => return no("store"),
        }
        Ok(())
    }
    fn s_inst(&mut self, o: &mut Of, i: u32, p: usize) -> Res<()> {
        let g = self.g;
        let x = o.fun.insts[i as usize];
        let (a, b) = (lc::Operand::of_bits(x.a), lc::Operand::of_bits(x.b));
        let v = match x.op {
            LOp::Nop => return Ok(()),
            LOp::Use => {
                let e = self.s_operand(o, a)?;
                match e.v() {
                    V::S(r) if rk(r) == LOC => {
                        let z = self.imm(0);
                        E::new(e.ty(), V::S(self.e2(op::OR, e.ty(), r, z)))
                    }
                    V::F(p, n) if rk(p) == LOC || rk(n) == LOC => {
                        let z = self.imm(0);
                        let p = self.e2(op::WADD, t::USIZE, p, z);
                        E::new(e.ty(), V::F(p, self.e2(op::WADD, t::USIZE, n, z)))
                    }
                    V::M(..) | V::L(..) => {
                        let d = self.memlocal(e.ty());
                        self.put(d, e);
                        E::new(e.ty(), V::M(d.p, 0))
                    }
                    _ => e,
                }
            }
            LOp::Bin => {
                let (l, r) = (self.s_operand(o, a)?, self.s_operand(o, b)?);
                use lc::BinOp::*;
                let k = match lc::BinOp::of_byte(x.flags).unwrap() {
                    Add => op::ADD,
                    Sub => op::SUB,
                    Mul => op::MUL,
                    Div => op::DIV,
                    Rem => op::REM,
                    BitAnd => op::AND,
                    BitOr => op::OR,
                    BitXor => op::XOR,
                    Shl => op::SHL,
                    Shr => op::SHR,
                    Eq => op::EQ,
                    Ne => op::NE,
                    Lt => op::LT,
                    Le => op::LE,
                    Gt => op::GT,
                    Ge => op::GE,
                };
                let ty = self.lty(o, x.ty)?;
                let (l, r, of) = (self.s(l), self.s(r), l.ty());
                E::new(ty, V::S(self.bin(k, of, l, r)))
            }
            LOp::Un => {
                let e = self.s_operand(o, a)?;
                let r = self.s(e);
                let r = match (x.flags, e.ty() == t::BOOL) {
                    (0, _) => {
                        let r = self.e1(op::NEG, e.ty(), r, 0);
                        self.tell(pn::NEG);
                        r
                    }
                    (_, true) => self.not(r),
                    _ => self.e1(op::NOT, e.ty(), r, 0),
                };
                E::new(e.ty(), V::S(r))
            }
            LOp::Cast => {
                let e = self.s_operand(o, a)?;
                let ty = self.lty(o, x.ty)?;
                self.cast(e, ty)
            }
            LOp::Borrow => {
                let e = self.place_of(o, lc::PlaceId(x.a))?;
                let ty = self.lty(o, x.ty)?;
                let v = match e.v() {
                    V::F(..) => e.v(),
                    _ => self.addr_of0(e),
                };
                E::new(ty, v)
            }
            LOp::Make => {
                let ty = self.lty(o, x.ty)?;
                let l: Vec<lc::Operand> = o.code.lists[x.a as usize..][..x.b as usize].to_vec();
                let l: Vec<E> = l.iter().map(|x| self.s_operand(o, *x)).collect::<Res<_>>()?;
                self.s_made(ty, x.n as u32, &l)?
            }
            LOp::Repeat => {
                let ty = self.lty(o, x.ty)?;
                let e = self.s_operand(o, a)?;
                let d = self.memlocal(ty);
                if self.cls(e.ty()) != Cls::Scalar {
                    return no("repeat");
                }
                let r = self.s(e);
                let n = Len::of(x.b).bits();
                (self.u(d.p), self.u(r));
                let at = self.b.extra.len() as u32;
                self.b.extra.extend([d.p, 0, r, n]);
                self.raw(op::FILL, Mode::NONE, e.ty(), at, 0);
                self.last_side = self.pos();
                E::new(ty, V::M(d.p, 0))
            }
            LOp::Call => {
                let lc::Callee::Fn { id, args, .. } = o.code.callees[x.b as usize] else {
                    return no("call of a value");
                };
                let Some(name) = lab_name(o.w, id) else { return no("constructor as a fn") };
                let Some(f) = g.own_fns().find(|f| our_name(g, *f).as_ref() == Some(&name)) else {
                    return no("call of the library");
                };
                let tys = lt::TypesOf { world: o.w, own: &o.code.types };
                let targs: Vec<Ty> = tys.list(args).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                let ret = self.lty(o, x.ty)?;
                let l: Vec<lc::Operand> = o.code.lists[x.a as usize..][..x.n as usize].to_vec();
                let base = self.args.len();
                for a in l {
                    let mut e = self.s_operand(o, a)?;
                    if self.cls(e.ty()) == Cls::Agg && matches!(a.view(), View::Copy(_)) {
                        let d = self.memlocal(e.ty());
                        self.put(d, e);
                        e = E::new(e.ty(), V::M(d.p, 0));
                    }
                    self.push_val(e);
                }
                let target = if targs.is_empty() {
                    f.bits()
                } else {
                    let at = self.b.gargs.len() as u32;
                    self.b.gargs.extend(&targs);
                    self.b.gcalls.push((f.into(), at, targs.len() as u32));
                    GENF | (self.b.gcalls.len() as u32 - 1)
                };
                self.emit_call(target, ret, base, ND, 0)
            }
            LOp::Variant => {
                let next = o.ex.get(p + 1).map(|n| o.fun.insts[*n as usize]);
                if next.is_some_and(|n| n.op == LOp::Switch && n.a == lc::Operand::value(i as usize).bits()) {
                    o.variants.insert(i, lc::PlaceId(x.a));
                    return Ok(());
                }
                let r = self.newlocal(t::U8.nth(2), 0);
                let e = self.place_of(o, lc::PlaceId(x.a))?;
                let n = g.adt(e.ty()).ok_or("variant")?.nvariants;
                let last = self.imm(n as i64 - 1);
                self.set(r, last);
                let end = self.label();
                for v in 0..n - 1 {
                    let c = self.s_is(o, lc::PlaceId(x.a), v)?;
                    let next = self.label();
                    self.br(false, c, next);
                    let v = self.imm(v as i64);
                    self.set(r, v);
                    self.jmp(end);
                    self.bind(next);
                }
                self.bind(end);
                E::new(t::U8.nth(2), V::S(mk(LOC, r)))
            }
            LOp::Len => {
                let e = self.place_of(o, lc::PlaceId(x.a))?;
                E::new(t::USIZE, V::S(self.length(e)?))
            }
            LOp::Bounds => {
                let e = self.place_of(o, lc::PlaceId(x.a))?;
                let n = self.length(e)?;
                let i = self.s_operand(o, b)?;
                let i = self.s(i);
                self.chk(op::CHKIDX, i, n, pn::INDEX);
                return Ok(());
            }
            LOp::Store => {
                let e = self.s_operand(o, b)?;
                return self.write(o, lc::PlaceId(x.a), e);
            }
            LOp::Join => {
                let j = &o.code.joins[x.a as usize];
                if !j.changes.is_empty() {
                    return no("a join that changes");
                }
                let e = self.s_operand(o, b)?;
                return self.write(o, j.place, e);
            }
            LOp::Drop => {
                let state = lc::DropState::of_byte(x.flags).unwrap();
                return self.one_drop(o, lc::PlaceId(x.a), state);
            }
            LOp::Jump => {
                self.jmp(o.labels[x.a as usize]);
                return Ok(());
            }
            LOp::Exit => {
                let to = o.fun.labels[x.b as usize];
                self.s_chain(o, x.a, to.chain.map_or(0, |c| c.0 + 1))?;
                self.jmp(o.labels[x.b as usize]);
                return Ok(());
            }
            LOp::Unless => {
                let e = self.s_operand(o, a)?;
                let c = self.s(e);
                self.br(false, c, o.labels[x.b as usize]);
                return Ok(());
            }
            LOp::Switch => {
                let cases = o.code.cases[x.b as usize..][..x.n as usize].to_vec();
                if let View::Value(n) = a.view() {
                    if let Some(at) = o.variants.get(&n).copied() {
                        for (v, to) in cases {
                            let c = self.s_is(o, at, v as u32)?;
                            self.br(true, c, o.labels[to.index()]);
                        }
                        return Ok(());
                    }
                }
                let e = self.s_operand(o, a)?;
                let r = self.s(e);
                for (v, to) in cases {
                    let v = self.imm(v as i64);
                    let c = self.bin(op::EQ, e.ty(), r, v);
                    self.br(true, c, o.labels[to.index()]);
                }
                return Ok(());
            }
            LOp::Return => {
                let e = self.s_operand(o, a)?;
                self.s_chain(o, x.b, 0)?;
                self.ret_(e);
                return Ok(());
            }
            LOp::Unreachable => {
                self.raw(op::TRAP, Trap::Never.into(), t::UNIT, 0, 0);
                self.dead = true;
                return Ok(());
            }
            LOp::Coerce => return no("coercion"),
            LOp::Closure => return no("closure"),
        };
        o.vals.insert(i, v);
        Ok(())
    }
    fn length(&mut self, e: E) -> Res<Ref> {
        match (self.g.itself(e.ty()), e.v()) {
            (Some(Tk::Array(_, n)), _) => Ok(self.len_val(n)),
            (_, V::F(_, n)) => Ok(n),
            _ => no("length"),
        }
    }
    fn s_is(&mut self, o: &mut Of, p: lc::PlaceId, v: u32) -> Res<Ref> {
        let g = self.g;
        let e = self.place_of(o, p)?;
        let a = *g.adt(e.ty()).ok_or("variant")?;
        let v = a.variants.nth(v);
        if self.cls(e.ty()) == Cls::Scalar {
            let e = self.pre0::<false>(e);
            let (r, d) = (self.s(e), self.imm(g.disc(v)));
            return Ok(self.bin(op::EQ, e.ty(), r, d));
        }
        let V::L(p, off) = e.v() else { return no("variant of what is in no memory") };
        Ok(self.has(e.ty(), p, off, v))
    }
}
