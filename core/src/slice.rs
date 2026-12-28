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
    static WORKER: Cell<Option<onepass::Worker>> = const { Cell::new(None) };
    static NOT: String = std::env::var("SLICE_NOT").unwrap_or_default();
    pub static OFF: Cell<bool> = const { Cell::new(false) };
    pub static LAB: Cell<usize> = const { Cell::new(0) };
    pub static MOVED: Cell<bool> = const { Cell::new(false) };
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
        let name = fx.g.name(fx.g.fns[f].name);
        // Those whose text for the lab is not what is compiled.
        let not = NOT.with(|n| n.split(',').any(|n| n == name));
        m == fx.g.root.peek() && name != "log" && !not
    }
}
pub fn missing(fx: &Fx, f: FnId, what: String) {
    eprintln!("SLICE missing {}: {what}", fx.g.name(fx.g.fns[f].name));
}
/// Nothing of it stays for today's reader.
pub fn undo(fx: &mut Fx) {
    fx.d.by_table = false;
    fx.pclos.clear();
    fx.args.clear();
    fx.need_safe = false;
}
pub fn done(fx: &mut Fx, f: FnId) {
    AT.set({
        let a = AT.get();
        [a[0], a[1], ticks(), a[3]]
    });
    if fx.need_safe {
        eprintln!("SLICE changed {}: an operand was changed before it was used", fx.g.name(fx.g.fns[f].name));
    }
    fx.need_safe = false;
    if std::env::var_os("SLICE_DUMP").is_some() {
        dump(fx);
    }
    STRICT.set(true);
    fx.finish();
    cost(fx, f, "new");
    STRICT.set(false);
    fx.need_safe = false;
    fx.d.by_table = false;
    say(fx, f, "took");
}
pub fn dump(fx: &Fx) {
    eprintln!("  loops {:?}", fx.b.loops.iter().skip(1).map(|l| (l.start, l.end)).collect::<Vec<_>>());
    let r = |r: Ref| format!("{}{}", ["%", "l", "&l", "#", "big", "obj"].get(rk(r) as usize >> rk(LOC).trailing_zeros()).unwrap_or(&"?"), ri(r));
    let mut due = fx.b.due.iter().peekable();
    for (n, i) in fx.b.insts.iter().enumerate() {
        while let Some(d) = due.next_if(|d| d.0 <= n as u32) {
            eprintln!("        due {}", d.1 as i32);
        }
        let l = i.refs(&fx.b.extra).map(r).collect::<Vec<_>>().join(" ");
        eprintln!("  %{n} {:?} x{} a{} b{} [{l}] {}", i.op(), i.x.0, i.a as i32, i.b as i32, if i.ty == Ty::NONE { String::new() } else { fx.tn(i.ty) });
    }
    for (n, x) in fx.b.nodes.iter().enumerate() {
        eprintln!("  node {n} {} at {} + {} x{} b{} up {}", fx.tn(x.ty), r(x.p), x.off, x.x, x.b as i32, x.up as i32);
    }
    eprintln!("  extra {:?}", fx.b.extra);
    eprintln!("  paths {:?}", fx.b.paths.iter().map(|p| (p.par as i32, p.fld as i32)).collect::<Vec<_>>());
}
pub fn say(fx: &Fx, f: FnId, what: &str) {
    if std::env::var_os("SLICE").is_some() && f >= fx.g.base.fns {
        eprintln!("SLICE {what} {} lab {} insts {} locals {} moved {}", fx.g.name(fx.g.fns[f].name), LAB.get(), fx.b.insts.len(), fx.b.locals.len(), MOVED.take() as u8);
    }
}
pub type Res<T> = Result<T, String>;
pub fn no<T>(what: impl Into<String>) -> Res<T> {
    Err(what.into())
}

#[derive(Clone, Copy)]
pub enum Home {
    None,
    Reg(u32, Ty),
    Mem(Ref, u32, Ty),
}
#[derive(Clone, Copy)]
pub struct Loop {
    pub head: u32,
    pub from: usize,
    pub to: usize,
}
/// A closure of the body: its number, type and captures' types. The first is none: the body itself.
#[derive(Clone)]
pub struct Clos {
    pub id: CloId,
    pub ty: Ty,
    pub caps: Vec<Ty>,
}
pub struct Of<'a> {
    pub w: &'static lw::World,
    pub code: &'a lc::Code,
    pub fun: &'a lc::FnCode,
    /// Which of `code.fns` it is, its first local, and the types of its captures.
    pub id: u32,
    pub first: u32,
    pub caps: Vec<Ty>,
    pub clos: Vec<Clos>,
    /// Of a closure that holds something: where that is, and its type.
    pub env: Option<(Ref, Ty)>,
    pub own: slice_own::Own,
    tys: HashMap<lt::Ty, Ty>,
    /// The instructions in the order in which they run, and where each is in that.
    pub ex: Vec<u32>,
    /// Places in `ex` behind which it goes on elsewhere.
    go: std::collections::HashSet<usize>,
    /// By instruction of the lab, the label before it.
    at_label: HashMap<u32, u32>,
    /// By first instruction of a loop: the label for jumps from within, and where it begins and ends in `ex`. The
    /// optimiser wants that others only fall into it.
    heads: HashMap<u32, (u32, usize, usize)>,
    /// The place in `ex` that is being written.
    here: usize,
    homes: Vec<Home>,
    in_mem: Vec<bool>,
    vals: HashMap<u32, E>,
    variants: HashMap<u32, lc::PlaceId>,
}
impl<'a> Of<'a> {
    pub fn new(w: &'static lw::World, code: &'a lc::Code, id: u32, clos: Vec<Clos>) -> Of<'a> {
        let fun = &code.fns[id as usize];
        let n = fun.insts.len() as u32;
        let ex: Vec<u32> =
            if fun.order.is_empty() { (0..n).collect() } else { fun.order.iter().flat_map(|r| r.0..r.1).collect() };
        let first = code.locals.iter().position(|l| l.owner.0 == id).unwrap_or(0) as u32;
        Of {
            w,
            code,
            fun,
            id,
            first,
            caps: clos[id as usize].caps.clone(),
            clos,
            env: None,
            own: Default::default(),
            tys: HashMap::new(),
            homes: vec![Home::None; code.locals.len()],
            in_mem: vec![false; code.locals.len()],
            vals: HashMap::new(),
            variants: HashMap::new(),
            ex,
            go: Default::default(),
            at_label: HashMap::new(),
            heads: HashMap::new(),
            here: 0,
        }
    }
    /// The label to jump to for the lab's `l`, or for instruction `i`.
    fn to(&self, l: u32) -> u32 {
        self.to_inst(self.fun.labels[l as usize].at)
    }
    fn to_inst(&self, i: u32) -> u32 {
        match self.heads.get(&i) {
            Some(h) if (h.1..h.2).contains(&self.here) => h.0,
            _ => self.at_label[&i],
        }
    }
    pub fn is_own(&self, l: usize) -> bool {
        self.code.locals[l].owner.0 == self.id
    }
    fn projs(&self, p: lc::Place) -> &'a [lc::Proj] {
        &self.code.projs[p.from as usize..][..p.len as usize]
    }
    pub fn same_place(&self, a: lc::PlaceId, b: lc::PlaceId) -> bool {
        let (a, b) = (self.code.places[a.index()], self.code.places[b.index()]);
        a.local == b.local && self.projs(a) == self.projs(b)
    }
    /// Which capture a variable of a fn around this closure is in, and how many steps of the way are done by that.
    pub fn captured(&self, p: lc::Place) -> Res<(usize, usize)> {
        for (k, c) in self.fun.captures.iter().enumerate() {
            let c = self.code.places[c.place.index()];
            if c.local == p.local && self.projs(p).starts_with(self.projs(c)) {
                return Ok((k, c.len as usize));
            }
        }
        no("a variable of the fn around it that is not captured")
    }
    pub fn closure_of(&self, ty: lt::Ty) -> Res<(usize, &'a lc::FnCode)> {
        match (lt::TypesOf { world: self.w, own: &self.code.types }).kind(ty) {
            lt::TyKind::Closure(c) => Ok((c.index(), &self.code.fns[c.index()])),
            _ => no("a closure of another type"),
        }
    }
    pub fn each_operand(&self, i: lc::Inst, f: &mut dyn FnMut(lc::Operand)) {
        let c = self.code;
        let (a, b) = (lc::Operand::of_bits(i.a), lc::Operand::of_bits(i.b));
        match i.op {
            LOp::Use | LOp::Un | LOp::Cast | LOp::Coerce | LOp::Repeat | LOp::Unless | LOp::Switch | LOp::Return => f(a),
            LOp::Bin => {
                f(a);
                f(b)
            }
            LOp::Bounds | LOp::Store | LOp::Join => f(b),
            LOp::Make => c.lists[i.a as usize..][..i.b as usize].iter().for_each(|x| f(*x)),
            LOp::Call => c.lists[i.a as usize..][..i.n as usize].iter().for_each(|x| f(*x)),
            _ => {}
        }
    }
}
impl<'g> Fx<'g> {
    pub fn s_slice(&mut self, f: FnId, ptys: &[Ty], pls: &[V]) -> Res<()> {
        use onepass::OnePass;
        use common::lab::Lab as _;
        let g = self.g;
        let w = world().unwrap();
        let Some(lf) = slice_calls::lab_fn(g, w, f).filter(|f| w.func(*f).body.is_some()) else {
            return no("not in the lab");
        };
        let lab = OnePass { tree: true };
        // One for all bodies, as a thread of the compiler would keep it.
        let mut worker = WORKER.with(|x| x.take()).unwrap_or_else(|| lab.worker(w));
        AT.set([ticks(), 0, 0, 0]);
        let checked = lab.check(&mut worker, w, w.func(lf).body.unwrap(), None);
        AT.set([AT.get()[0], ticks(), 0, 0]);
        WORKER.with(|x| x.set(Some(worker)));
        if std::env::var_os("SLICE_DUMP").is_some() {
            if let Some(c) = &checked.code {
                eprintln!("LAB {}\n  places {:?}\n  projs {:?}", g.name(g.fns[f].name), c.places, c.projs);
                for (k, f) in c.fns.iter().enumerate() {
                    eprintln!(" fn {k} order {:?} labels {:?}\n  drops {:?}\n  parts {:?} unwind {:?} captures {:?}", f.order, f.labels, f.drops, f.parts, f.unwind, f.captures);
                    f.insts.iter().enumerate().for_each(|(n, i)| {
                        eprintln!("  {n} {:?} f{} n{} a {:?} b {:?}", i.op, i.flags, i.n, lc::Operand::of_bits(i.a), lc::Operand::of_bits(i.b))
                    });
                }
            }
        }
        LAB.set(checked.code.as_ref().map_or(0, |c| c.fns.iter().map(|f| f.insts.len()).sum()));
        let Some(code) = &checked.code else { return no(format!("errors {:?}", checked.errors)) };
        // What today's reader notes while it reads is not wanted: this has a table of its own.
        self.dr = false;
        (self.d.by_table, self.d.table_top) = (self.unw, NONE);
        self.d.table_keep.clear();
        self.pclos.clear();
        let clos = self.s_closures(w, code)?;
        for n in 1..code.fns.len() {
            self.s_closure(w, code, n, &clos)?;
        }
        let mut o = Of::new(w, code, 0, clos);
        self.slice1(&mut o, ptys, pls)
    }
    /// The type `t` of the lab's tables, whose parameters are not those of the body.
    pub(super) fn lty_world(&mut self, o: &mut Of, t: lt::Ty) -> Res<Ty> {
        self.lty(o, t)
    }
    pub(super) fn lty(&mut self, o: &mut Of, t: lt::Ty) -> Res<Ty> {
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
            K::Ref { mutable, to } => {
                let t = self.lty(o, to)?;
                self.ptr_to(t, if mutable { MUTREF } else { REF })
            },
            K::Adt(a, l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                let id = self.s_adt(o.w, a)?;
                let mut l = l;
                // An allocator, of which the lab knows nothing.
                for _ in l.len()..g.adts[id].np as usize {
                    l.push(g.adts[g.lang_adt(La::GLOBAL)].ty);
                }
                if l.is_empty() { g.adts[id].ty } else { g.intern_app(id, &l) }
            }
            K::Param(n) => Ty::param(n),
            K::Closure(c) => o.clos[c.index()].ty,
            K::FnDef(f, l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                let (f, l) = self.s_fn(o, f, l)?;
                g.intern(Tk::FnDef(f, if l.is_empty() { t::UNIT } else { g.intern_tuple(&l) }))
            }
            K::FnPtr(l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                g.intern(Tk::FnPtr(g.intern_tuple(&l), t::UNMARKED))
            }
            K::Assoc(a, l) => {
                let l: Vec<Ty> = tys.list(l).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                self.s_assoc(o.w, a, &l)?
            }
            K::Dyn(..) => return no("dyn"),
            _ => return no("type"),
        };
        o.tys.insert(t, r);
        Ok(r)
    }
    pub(super) fn slice1(&mut self, o: &mut Of, ptys: &[Ty], pls: &[V]) -> Res<()> {
        let (code, fun) = (o.code, o.fun);
        // Which locals have to be in memory.
        for (n, l) in code.locals.iter().enumerate() {
            if !o.is_own(n) {
                continue;
            }
            let ty = self.lty(o, l.ty)?;
            o.in_mem[n] = !matches!(self.cls(ty), Cls::Scalar | Cls::Fat | Cls::Unit) || self.nd(ty);
        }
        for i in &fun.insts {
            if i.op == LOp::Borrow {
                let p = code.places[i.a as usize];
                let through = code.projs[p.from as usize..][..p.len as usize].contains(&lc::Proj::Deref);
                if !through {
                    o.in_mem[p.local.index()] = true;
                }
            }
            if i.op == LOp::Closure {
                for c in &o.closure_of(i.ty)?.1.captures {
                    let p = code.places[c.place.index()];
                    if c.by != lc::By::Move && !o.projs(p).contains(&lc::Proj::Deref) {
                        o.in_mem[p.local.index()] = true;
                    }
                }
            }
        }
        self.find_flags(o)?;
        if o.ex.is_empty() {
            // A closure that is made where nobody comes.
            self.raw(op::TRAP, Trap::Never.into(), t::UNIT, 0, 0);
            self.dead = true;
            return Ok(());
        }
        let order = slice_order::order(code, fun, &o.ex)?;
        o.ex = order.ex;
        let (go, mut loops): (HashMap<usize, u32>, _) = (order.go.into_iter().collect(), order.loops);
        o.go = go.keys().copied().collect();
        if order.moved {
            MOVED.set(true);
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
        for k in 0..fun.params as usize {
            let n = o.first as usize + k;
            if !o.is_own(n) {
                return no("parameters that are not together");
            }
            let ty = self.lty(o, code.locals[n].ty)?;
            if ty != ptys[k] {
                return no(format!("parameter {k}: {} and {}", self.tn(ty), self.tn(ptys[k])));
            }
            o.homes[n] = match pls[k] {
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
        for at in fun.labels.iter().map(|l| l.at).chain(go.values().copied()) {
            if !o.at_label.contains_key(&at) {
                let l = self.label();
                o.at_label.insert(at, l);
            }
        }
        for l in &loops {
            let head = self.label();
            o.heads.insert(l.head, (head, l.from, l.to));
        }
        let mut open: Vec<(usize, u32)> = vec![];
        for p in 0..o.ex.len() {
            let i = o.ex[p];
            o.here = p;
            while open.last().is_some_and(|l| l.0 == p) {
                self.end_loop(&mut open);
            }
            for l in begins.remove(&p).unwrap_or_default() {
                self.begin_local(o, l)?;
            }
            for l in loops.iter().filter(|l| l.from == p) {
                if let Some(l) = o.at_label.get(&i) {
                    self.bind(*l);
                }
                // A condition that is known leaves it out.
                if self.dead {
                    continue;
                }
                let head = o.heads[&l.head].0;
                let id = self.b.loops.len() as u32;
                let at = self.pos();
                self.b.loops.push(LoopRange { start: at, end: 0, calls: 0 });
                self.loopstack.push(id);
                self.b.labels[head as usize].refs += 1;
                open.push((l.to, head));
                self.bind(head);
            }
            if let Some(l) = o.at_label.get(&i).filter(|_| !o.heads.contains_key(&i)) {
                self.bind(*l);
            }
            if self.dead {
                continue;
            }
            if self.d.by_table {
                self.due_before(o, i)?;
            }
            self.s_inst(o, i, p)?;
            self.note_fresh(o, i);
            if let Some(to) = go.get(&p) {
                if !self.dead {
                    self.jmp(o.to_inst(*to));
                }
            }
        }
        while !open.is_empty() {
            self.end_loop(&mut open);
        }
        if !self.dead {
            return no("no end");
        }
        Ok(())
    }
    fn end_loop(&mut self, open: &mut Vec<(usize, u32)>) {
        let (_, head) = open.pop().unwrap();
        self.b.labels[head as usize].refs -= 1;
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
        let list = |a: u32, n: u32, f: &mut dyn FnMut(usize)| {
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
            LOp::Closure => {
                for x in &o.closure_of(i.ty).unwrap().1.captures {
                    place(c, x.place.0, f);
                }
            }
            LOp::Make => list(i.a, i.b, f),
            LOp::Call => list(i.a, i.n as u32, f),
            _ => {}
        }
    }
    pub(super) fn begin_local(&mut self, o: &mut Of, l: usize) -> Res<()> {
        if !o.is_own(l) || !matches!(o.homes[l], Home::None) {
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
    pub(super) fn place_of(&mut self, o: &mut Of, p: lc::PlaceId) -> Res<E> {
        let place = o.code.places[p.index()];
        let g = self.g;
        let mut projs = o.projs(place);
        let mut e = if o.is_own(place.local.index()) {
            match o.homes[place.local.index()] {
                Home::None => return no("a local that does not begin"),
                Home::Reg(l, ty) => E::new(ty, if self.cls(ty) == Cls::Unit { V::Unit } else { V::Var(l) }),
                Home::Mem(p, x, ty) => E::new(ty, V::L(p, x)),
            }
        } else {
            let (k, n) = o.captured(place)?;
            projs = &projs[n..];
            let (env, clo) = o.env.ok_or("captures of a closure that has none")?;
            let ty = o.caps[k];
            let e = if self.cls(ty) == Cls::Unit {
                E::new(ty, V::Unit)
            } else {
                E::new(ty, V::L(self.e1(op::FIELD, clo, env, k as u32), 0))
            };
            if o.fun.captures[k].by == lc::By::Move { e } else { self.behind_ref(e)? }
        };
        for x in projs {
            match *x {
                lc::Proj::Deref => {
                    e = if mods(e.ty()) == 0 {
                        let ty = e.ty();
                        self.unbox(e, ty)
                    } else {
                        self.behind_ref(e)?
                    };
                }
                lc::Proj::Field { variant, field } => {
                    let V::L(p, off) = e.v() else { return no("field of what is in no memory") };
                    let ty = e.ty();
                    let (n, fty) = self.s_field(ty, variant, field)?;
                    e = if self.conc(ty) {
                        g.layout(ty);
                        E::new(fty, V::L(p, off + g.field_off(ty, n) as u32))
                    } else {
                        let q = self.addr(p, off);
                        E::new(fty, V::L(self.e1(op::FIELD, ty, q, n), 0))
                    };
                }
                lc::Proj::Index(i) => {
                    let i = self.s_operand(o, i)?;
                    let i = self.s(i);
                    e = self.element(e, i)?;
                }
                lc::Proj::At { index, from_end } => {
                    let mut i = self.imm(index as i64);
                    if from_end {
                        let n = self.length(e)?;
                        i = self.e2(op::WSUB, t::USIZE, n, i);
                    }
                    e = self.element(e, i)?;
                }
                lc::Proj::Sub { from, to } => {
                    let n = self.length(e)?;
                    let i = self.imm(from as i64);
                    let (ty, at) = (e.ty(), self.element(e, i)?);
                    let V::L(p, off) = at.v() else { return no("a run of elements") };
                    e = match g.itself(ty) {
                        Some(Tk::Array(of, n)) => {
                            E::new(g.intern(Tk::Array(of, Len::of(n.or_many() - from - to))), V::L(p, off))
                        }
                        _ => {
                            let p = self.addr(p, off);
                            let less = self.imm((from + to) as i64);
                            E::new(ty, V::F(p, self.e2(op::WSUB, t::USIZE, n, less)))
                        }
                    };
                }
            }
        }
        Ok(e)
    }
    fn behind_ref(&mut self, e: E) -> Res<E> {
        let to = self.g.deref(e.ty()).1;
        Ok(match self.pre0::<false>(e).v() {
            V::S(p) => E::new(to, V::L(p, 0)),
            V::F(p, n) => E::new(to, V::F(p, n)),
            _ => return no("*"),
        })
    }
    fn element(&mut self, e: E, i: Ref) -> Res<E> {
        let (el, p, off) = match (self.g.itself(e.ty()), e.v()) {
            (Some(Tk::Array(el, _)), V::L(p, off)) => (el, p, off),
            (Some(Tk::Slice(el)), V::F(p, _)) => (el, p, 0),
            _ => return no("index"),
        };
        let p = self.e2(op::ELEM, el, p, i);
        Ok(E::new(el, V::L(p, off)))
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
            lc::Const::Str(s) => return self.s_text(o.w, *s),
            lc::Const::Item(_) => return no("const item"),
            lc::Const::Ref(c) => return self.s_lent_constant(o, ty, *c),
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
    /// Reads it now or as late as the instruction that uses it: the lab promises that nothing is between.
    pub(super) fn s_operand(&mut self, o: &mut Of, x: lc::Operand) -> Res<E> {
        match x.view() {
            View::Value(n) => {
                if o.variants.contains_key(&n) {
                    return no("the number of a variant as a value");
                }
                o.vals.get(&n).copied().ok_or("a value that is not there".into())
            }
            View::Copy(p) | View::Move(p) => {
                let e = self.place_of(o, p)?;
                let v = self.pre0::<false>(e);
                if matches!(x.view(), View::Move(_)) && self.nd(e.ty()) {
                    self.tell_flags(o, p, false)?;
                }
                Ok(v)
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
        if self.nd(to.ty()) {
            self.tell_flags(o, p, true)?;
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
            LOp::Call => self.s_called(o, x)?,
            LOp::Variant => {
                let next = o.ex.get(p + 1).map(|n| o.fun.insts[*n as usize]);
                if next.is_some_and(|n| n.op == LOp::Switch && n.a == lc::Operand::value(i as usize).bits()) {
                    o.variants.insert(i, lc::PlaceId(x.a));
                    return Ok(());
                }
                let r = self.newlocal(t::U8.nth(2), 0);
                let e = self.place_of(o, lc::PlaceId(x.a))?;
                self.tagc = NOTAG;
                self.scrut_tag(e);
                let n = g.adt(e.ty()).ok_or("variant")?.nvariants;
                let last = self.imm(n as i64 - 1);
                self.set(r, last);
                let end = self.label();
                for v in 0..n - 1 {
                    let c = self.s_is(e, v)?;
                    let next = self.label();
                    self.br(false, c, next);
                    let v = self.imm(v as i64);
                    self.set(r, v);
                    self.jmp(end);
                    self.bind(next);
                }
                self.bind(end);
                self.tagc = NOTAG;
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
                let mut e = self.s_operand(o, b)?;
                if let Some(c) = j.changes.iter().find(|c| i < c.0) {
                    let ty = self.type_at(o, j.place)?;
                    e = self.s_coerce(e, c.1, ty)?;
                }
                return self.write(o, j.place, e);
            }
            LOp::Drop => {
                let next = o.ex.get(p + 1).map(|n| o.fun.insts[*n as usize]);
                return self.drop_before(o, x, next);
            }
            LOp::Jump => {
                self.jmp(o.to(x.a));
                return Ok(());
            }
            LOp::Exit => {
                let to = o.fun.labels[x.b as usize];
                self.s_chain(o, x.a, to.chain.map_or(0, |c| c.0 + 1))?;
                self.jmp(o.to(x.b));
                return Ok(());
            }
            LOp::Unless => {
                let e = self.s_operand(o, a)?;
                let c = self.s(e);
                self.br(false, c, o.to(x.b));
                return Ok(());
            }
            LOp::Switch => {
                let cases = o.code.cases[x.b as usize..][..x.n as usize].to_vec();
                let go_on = o.go.contains(&p);
                if let View::Value(n) = a.view() {
                    if let Some(at) = o.variants.get(&n).copied() {
                        // Nobody comes to what is behind the last one.
                        let all = !go_on
                            && o.ex.get(p + 1).is_some_and(|n| {
                                o.fun.insts[*n as usize].op == LOp::Unreachable && !o.at_label.contains_key(n)
                            });
                        let e = self.place_of(o, at)?;
                        self.tagc = NOTAG;
                        self.scrut_tag(e);
                        for (k, (v, to)) in cases.iter().enumerate() {
                            if all && k + 1 == cases.len() {
                                self.jmp(o.to(to.0));
                                break;
                            }
                            let c = self.s_is(e, *v as u32)?;
                            self.br(true, c, o.to(to.0));
                        }
                        self.tagc = NOTAG;
                        return Ok(());
                    }
                }
                let e = self.s_operand(o, a)?;
                let r = self.s(e);
                for (v, to) in cases {
                    let v = self.imm(v as i64);
                    let c = self.bin(op::EQ, e.ty(), r, v);
                    self.br(true, c, o.to(to.0));
                }
                return Ok(());
            }
            LOp::Return => {
                let mut e = self.s_operand(o, a)?;
                // The drops may change it, or free the box that it is in.
                let behind = match a.view() {
                    View::Copy(_) => true,
                    View::Move(q) => o.projs(o.code.places[q.index()]).contains(&lc::Proj::Deref),
                    _ => false,
                };
                if x.b != 0 && behind && matches!(e.v(), V::M(..)) {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    e = E::new(e.ty(), V::M(d.p, 0));
                }
                self.s_chain(o, x.b, 0)?;
                self.drop_env(o)?;
                self.ret_(e);
                return Ok(());
            }
            LOp::Unreachable => {
                self.raw(op::TRAP, Trap::Never.into(), t::UNIT, 0, 0);
                self.dead = true;
                return Ok(());
            }
            LOp::Coerce => {
                let e = self.s_operand(o, a)?;
                let ty = self.lty(o, x.ty)?;
                self.s_coerce(e, lc::Coercion::of_byte(x.flags).unwrap(), ty)?
            }
            LOp::Closure => self.s_make_closure(o, x.ty)?,
        };
        o.vals.insert(i, v);
        Ok(())
    }
    fn s_coerce(&mut self, e: E, how: lc::Coercion, ty: Ty) -> Res<E> {
        Ok(match how {
            lc::Coercion::Unsize => self.coerce(e, ty),
            _ => {
                let e = self.reify(e);
                E::new(ty, e.v())
            }
        })
    }
    fn length(&mut self, e: E) -> Res<Ref> {
        match (self.g.itself(e.ty()), e.v()) {
            (Some(Tk::Array(_, n)), _) => Ok(self.len_val(n)),
            (_, V::F(_, n)) => Ok(n),
            _ => no("length"),
        }
    }
    fn s_is(&mut self, e: E, v: u32) -> Res<Ref> {
        let g = self.g;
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

pub use common::ticks::ticks;
thread_local! {
    /// At the start, after the check, after the lowering; what the names of the trial took in that.
    pub static AT: Cell<[u64; 4]> = const { Cell::new([0; 4]) };
    pub static COST: bool = std::env::var_os("SLICE_COST").is_some();
}
pub fn cost(fx: &Fx, f: FnId, what: &str) {
    if COST.with(|c| *c) && f >= fx.g.base.fns {
        let (end, a) = (ticks(), AT.get());
        let clos = fx.pclos.iter().map(|c| &c.body);
        let all = || std::iter::once(&fx.b).chain(clos.clone());
        let flags: usize = all().map(|b| b.locals.iter().filter(|l| l.flags & DFLAG != 0).count()).sum();
        let sets: usize = all().map(|b| b.insts.iter().filter(|i| i.op() == op::DSET).count()).sum();
        let (n, nodes): (usize, usize) = (all().map(|b| b.insts.len()).sum(), all().map(|b| b.nodes.len()).sum());
        eprintln!(
            "COST {what} {} {} {} {} {} {flags} {sets} {nodes} {n}",
            fx.g.name(fx.g.fns[f].name), a[1] - a[0], (a[2] - a[1]).saturating_sub(a[3]), a[3], end - a[2]
        );
    }
}
