//! From our own instructions to the form of `opt/`.
//!
//! In here a value of 8 or 16 bits is held in 32, extended as its type says, as our own generator does it.
use super::{Named, NotYet, Noted, Piece};
use crate::{cabi, cg::*, glob::*, ir::*, layouts::Is, places::*};
use derust_opt::map::HashMap;
use derust_opt::{
    build::{Builder, Variable},
    entity::Key,
    func::{
        self as o, Atomic, Binary, Block, Callee, Compare, Convert, Edge, Effect, End, Func, Pure, Type, Unary, Value,
    },
};
use std::sync::Arc;

pub type Res<T> = Result<T, NotYet>;

pub fn body<I: Send + Sync>(cg: &mut Cg<I>, g: &G, b: &Ir, is_main: bool, me: Option<CodeRef>) -> Res<(Func, Named)>
where
    Cg<I>: Emit,
{
    if b.lib & crate::pre::NAKED != 0 || b.win {
        return Err(NotYet("naked, or as on Windows"));
    }
    if g.unwind && b.stop != 0 {
        return Err(NotYet("a fn that catches panics"));
    }
    if g.lines {
        return Err(NotYet("line numbers for a debugger"));
    }
    // So that `drop1` and `done`, which count uses, do nothing.
    cg.uses.clear();
    cg.uses.resize(b.insts.len(), 255);
    let mut to = Builder::default();
    let at = to.f.block();
    let mut t = Translator {
        cg,
        g,
        b,
        to,
        at,
        is_dead: false,
        is_main,
        returns: 0,
        held: vec![Held::Nothing; b.insts.len()],
        homes: vec![Home::Nowhere; b.locals.len()],
        labels: vec![None; b.labels.len()],
        named: Named::default(),
        symbols: HashMap::default(),
        second: None,
        now: 0,
        piece: None,
        due: 0,
        seen: vec![],
    };
    if let Some(me) = me {
        t.to.f.own = Some(t.symbol(me.bits()));
    }
    t.all()?;
    t.named.seen = std::mem::take(&mut t.seen);
    Ok((t.to.finish(), t.named))
}

/// What the type of a parameter promises of the memory that it leads to.
fn promise(g: &G, t: Ty) -> o::Promise {
    if mods(t) == 0 {
        return o::Promise::None;
    }
    let (how, to) = g.deref(t);
    let is_dyn = mods(to) == 0 && g.is_dyn(to);
    match how {
        REF if !is_dyn && !g.cells(to) => match g.tys[to.base()] {
            _ if mods(to) != 0 => o::Promise::Fixed(g.pw as u32),
            _ if to == t::STR => o::Promise::Fixed(o::ALL),
            Tk::Slice(e) if !g.cells(e) => o::Promise::Fixed(o::ALL),
            Tk::Slice(_) => o::Promise::None,
            Tk::Array(..) => o::Promise::Fixed(o::ALL),
            _ if g.no_size(to) => o::Promise::None,
            _ => o::Promise::Fixed(g.layout(to).size),
        },
        MUTREF if !is_dyn && !stays(g, to, 0) => o::Promise::Alone,
        _ => o::Promise::None,
    }
}
/// May something in a value of type `t` know its address, as in the future of an `async` block? For such a one `&mut`
/// promises nothing.
fn stays(g: &G, t: Ty, depth: u32) -> bool {
    if mods(t) != 0 || t.is_prim() {
        return false;
    }
    if depth > 40 {
        return true;
    }
    match g.tys[t] {
        Tk::Array(e, _) | Tk::Slice(e) => stays(g, e, depth + 1),
        Tk::Closure(c, _) if g.clos[c].kind.is_block() => true,
        Tk::Dyn(..) => true,
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if g.name(g.adts[a].name) == "PhantomPinned" => true,
        Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..) => {
            !g.parts(t, |t| stays(g, t, depth + 1)).is_empty()
        }
        _ => false,
    }
}

/// What an instruction has given: not computed yet, if the one that reads it may take it as it is.
#[derive(Clone, Copy)]
pub enum Held {
    Nothing,
    Value(Value),
    /// An address.
    Place(o::Place),
    Truth(Value),
}
/// Where a local lives.
#[derive(Clone, Copy)]
pub enum Home {
    Nowhere,
    Variable(Variable, Type),
    Memory(o::Place),
}

pub struct Translator<'a, I> {
    pub cg: &'a mut Cg<I>,
    pub g: &'a G,
    pub b: &'a Ir<'a>,
    pub to: Builder,
    pub at: Block,
    /// Is there no way to where it is?
    is_dead: bool,
    is_main: bool,
    /// How many registers the result takes.
    returns: usize,
    held: Vec<Held>,
    pub homes: Vec<Home>,
    /// The block of a label, and whether it is there already.
    labels: Vec<Option<(Block, bool)>>,
    named: Named,
    symbols: HashMap<u32, o::Symbol>,
    /// The second result of the last call.
    pub second: Option<Value>,
    /// The instruction that is translated.
    pub now: usize,
    /// The next piece of a value that is dropped in pieces.
    pub piece: Option<Piece>,
    /// How many of `Ir::due` are for it or those before.
    due: usize,
    /// The locals that a panic may want to have, with their places in the frame.
    pub seen: Vec<(usize, o::Slot, u32)>,
}

/// The type that holds a value of kind `k`.
pub fn holds(k: u8) -> Type {
    match (k & FL != 0, k & 3) {
        (true, 3) => Type::F64,
        (true, _) => Type::F32,
        (_, 3) => Type::I64,
        _ => Type::I32,
    }
}
/// The type of as many bits.
fn exact(k: u8) -> Type {
    [Type::I8, Type::I16, Type::I32, Type::I64][(k & 3) as usize]
}
pub fn behind(p: o::Place, by: i32) -> o::Place {
    o::Place { offset: p.offset + by, ..p }
}
pub fn there(base: Value) -> o::Place {
    o::Place { base, offset: 0 }
}

impl<I: Send + Sync> Translator<'_, I>
where
    Cg<I>: Emit,
{
    // ---- values
    pub fn number(&mut self, t: Type, v: i64) -> Value {
        self.to.f.number(t, v)
    }
    pub fn pure(&mut self, p: Pure) -> Value {
        self.to.pure(p)
    }
    pub fn binary(&mut self, op: Binary, a: Value, b: Value) -> Value {
        self.pure(Pure::Binary(op, a, b))
    }
    pub fn compare(&mut self, op: Compare, a: Value, b: Value) -> Value {
        self.pure(Pure::Compare(op, a, b))
    }
    fn select(&mut self, c: Value, yes: Value, no: Value) -> Value {
        self.pure(Pure::Select(c, yes, no))
    }
    pub fn convert(&mut self, op: Convert, to: Type, v: Value) -> Value {
        self.pure(Pure::Convert(op, to, v))
    }
    pub fn step(&mut self, e: Effect) -> Vec<Value> {
        self.to.f.step(self.at, e)
    }
    fn one(&mut self, e: Effect) -> Value {
        self.step(e)[0]
    }
    pub fn type_of(&self, v: Value) -> Type {
        self.to.f.type_of(v)
    }
    /// The bits of `v` as another type.
    pub fn turn(&mut self, v: Value, to: Type) -> Value {
        let from = self.type_of(v);
        if from == to {
            return v;
        }
        match (from.is_float(), to.is_float()) {
            (false, false) => self.convert(
                if to.bits() < from.bits() {
                    Convert::Truncate
                } else {
                    Convert::ZeroExtend
                },
                to,
                v,
            ),
            _ if from.bits() == to.bits() => self.convert(Convert::Bits, to, v),
            (true, _) => {
                let bits = self.convert(Convert::Bits, if from == Type::F32 { Type::I32 } else { Type::I64 }, v);
                self.turn(bits, to)
            }
            (false, true) => {
                let bits = self.turn(v, if to == Type::F32 { Type::I32 } else { Type::I64 });
                self.turn(bits, to)
            }
        }
    }
    pub fn address(&mut self, p: o::Place) -> Value {
        if p.offset == 0 {
            return p.base;
        }
        let by = self.number(Type::PTR, p.offset as i64);
        self.binary(Binary::Add, p.base, by)
    }
    pub fn plain(&mut self, v: Held) -> Value {
        match v {
            Held::Value(v) => v,
            Held::Place(p) => self.address(p),
            Held::Truth(c) => self.convert(Convert::ZeroExtend, Type::I32, c),
            // The result of a call that has none, in a branch for values of another size.
            Held::Nothing => self.number(Type::I64, 0),
        }
    }
    pub fn local(&mut self, l: usize) -> Value {
        match self.homes[l] {
            Home::Variable(x, _) => self.to.read(self.at, x),
            Home::Memory(p) => {
                let k = self.cg.kinds[l];
                self.load(k, p)
            }
            Home::Nowhere => self.number(Type::I64, 0),
        }
    }
    fn set_local(&mut self, l: usize, v: Value) {
        match self.homes[l] {
            Home::Variable(x, t) => {
                let v = self.turn(v, t);
                self.to.write(self.at, x, v);
            }
            Home::Memory(p) => {
                let k = self.cg.kinds[l];
                self.store(k, v, p);
            }
            Home::Nowhere => {}
        }
    }
    /// What operand `r` is.
    pub fn get(&mut self, r: Ref) -> Held {
        match rk(r) {
            TMP => {
                let i = ri(r);
                if self.b.insts[i].x & CROSS != 0 {
                    Held::Value(self.local(cross(self.b, i)))
                } else {
                    self.held[i]
                }
            }
            LOC => Held::Value(self.local(ri(r))),
            ADDR => match self.homes[ri(r)] {
                Home::Memory(p) => Held::Place(p),
                _ => Held::Nothing,
            },
            IMM | BIG => {
                let v = self.b.cval(r).expect("it is a constant");
                Held::Value(self.number(Type::I64, v))
            }
            _ => Held::Value(self.object(ri(r) as u32)),
        }
    }
    pub fn value(&mut self, r: Ref, t: Type) -> Value {
        if let Some(v) = self.b.cval(r) {
            return self.number(t, v);
        }
        let v = self.get(r);
        let v = self.plain(v);
        self.turn(v, t)
    }
    pub fn place(&mut self, r: Ref) -> o::Place {
        match self.get(r) {
            Held::Place(p) => p,
            v => {
                let v = self.plain(v);
                there(self.turn(v, Type::I64))
            }
        }
    }
    /// `target`: as in a relocation.
    pub fn symbol(&mut self, target: u32) -> o::Symbol {
        let l = &mut self.named.symbols;
        *self.symbols.entry(target).or_insert_with(|| {
            l.push(target);
            o::Symbol::new(l.len() - 1)
        })
    }
    pub fn object(&mut self, n: u32) -> Value {
        /// Larger ones are read by numbers that nobody knows here.
        const SMALL: usize = 2048;
        let s = self.symbol(ROBJ | n);
        let o = self.g.ob(n as usize);
        // A static has its value only once somebody has asked for it.
        if !o.var && o.align != 0 && o.bytes.len() <= SMALL && !self.to.f.data.contains_key(&s) {
            let addresses = o.relocs.iter().map(|r| (r.0, r.0 + 8));
            let holes = o.unset.iter().copied().chain(addresses).collect();
            self.to.f.data.insert(s, Arc::new(o::Data { bytes: o.bytes.clone(), holes }));
        }
        self.pure(Pure::SymbolAddress(s, 0))
    }
    /// The value of instruction `i`.
    pub fn set(&mut self, i: usize, v: Held) {
        let ins = self.b.insts[i];
        if ins.x & CROSS == 0 {
            self.held[i] = v;
        } else if ins.uses != 0 {
            let v = self.plain(v);
            self.set_local(cross(self.b, i), v);
        }
    }

    // ---- memory
    pub fn load(&mut self, k: u8, p: o::Place) -> Value {
        if k & FL == 0 && k & 3 < 2 {
            let v = self.one(Effect::Load(exact(k), p));
            return self.widen(v, k);
        }
        self.one(Effect::Load(holds(k), p))
    }
    pub fn store(&mut self, k: u8, v: Value, p: o::Place) {
        let v = self.turn(v, if k & FL == 0 { exact(k) } else { holds(k) });
        self.step(Effect::Store(p, v));
    }
    pub fn copy(&mut self, to: o::Place, from: o::Place, bytes: u32) {
        if bytes != 0 {
            self.step(Effect::Copy { to, from, bytes });
        }
    }
    /// Does `f` with each number from 0 to `n`, which is not 0.
    fn count(&mut self, n: i64, f: impl FnOnce(&mut Self, Value)) {
        let i = self.to.variable(Type::I64);
        let zero = self.number(Type::I64, 0);
        self.to.write(self.at, i, zero);
        let (top, end) = (self.to.f.block(), self.to.f.block());
        self.go_to(top);
        self.at = top;
        let v = self.to.read(top, i);
        f(self, v);
        let one = self.number(Type::I64, 1);
        let next = self.binary(Binary::Add, v, one);
        self.to.write(self.at, i, next);
        let n = self.number(Type::I64, n);
        let more = self.compare(Compare::NotEqual, next, n);
        self.branch(more, top, end);
        self.at = end;
    }

    // ---- control
    fn end(&mut self, e: End) {
        self.to.f.blocks[self.at].end = e;
    }
    fn go_to(&mut self, to: Block) {
        self.end(End::Jump(Edge { to, arguments: vec![] }));
    }
    fn branch(&mut self, c: Value, yes: Block, no: Block) {
        let edge = |to| Edge { to, arguments: vec![] };
        self.end(End::Branch(c, edge(yes), edge(no)));
    }
    fn label(&mut self, l: u32) -> (usize, Block) {
        let l = Cg::<I>::label(self.b, l) as usize;
        let f = &mut self.to.f;
        (l, self.labels[l].get_or_insert_with(|| (f.block(), false)).0)
    }
    fn truth(&mut self, v: Held) -> Value {
        match v {
            Held::Truth(c) => c,
            v => {
                let v = self.plain(v);
                let v = self.turn(v, Type::I32);
                let zero = self.number(Type::I32, 0);
                self.compare(Compare::NotEqual, v, zero)
            }
        }
    }
    /// Does what `f` does only if `c`.
    pub fn only_if(&mut self, c: Value, f: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
        let (yes, end) = (self.to.f.block(), self.to.f.block());
        self.branch(c, yes, end);
        self.at = yes;
        f(self)?;
        self.go_to(end);
        self.at = end;
        Ok(())
    }
    /// The kind of message that instruction `i` has, if it says something.
    pub fn told(&self, i: usize) -> Option<u32> {
        let l = &self.b.at;
        l.binary_search_by_key(&(i as u32), |a| a.i).ok().map(|k| l[k].what())
    }
    /// What there is to say about a call: that its place is told, as `site` says, and what is due if it panics.
    /// `piece`: it drops that one of the pieces of a value, after which the others are due.
    pub fn note(&mut self, site: Option<u32>, piece: Option<Piece>) -> Option<o::Note> {
        let due = self
            .due
            .checked_sub(1)
            .filter(|_| self.g.unwind)
            .map_or(NONE, |k| self.b.due[k].1);
        if site.is_none() && due == NONE && piece.is_none() {
            return None;
        }
        self.named.notes.push(Noted { site, due, piece });
        Some(o::Note::new(self.named.notes.len() - 1))
    }
    /// The places that a call names for that note: of those locals that are due just then.
    pub fn seen_by(&mut self, note: Option<o::Note>) -> Vec<o::Slot> {
        let Some(n) = note.filter(|_| self.g.unwind) else {
            return vec![];
        };
        let (mut due, piece) = (self.named.notes[n.index()].due, self.named.notes[n.index()].piece);
        let mut asked: Vec<usize> = vec![];
        while due != NONE {
            asked.extend(self.asked_by_node(due));
            due = self.b.nodes[due as usize].up;
        }
        let mut l: Vec<o::Slot> = vec![];
        if let Some(p) = piece {
            asked.extend(self.asked_by_drop(self.b.insts[p.drop]));
            l.extend(p.at);
        }
        l.extend(self.seen.iter().filter(|x| asked.contains(&x.0)).map(|x| x.1));
        l.sort();
        l.dedup();
        l
    }
    /// The locals that operand `r` leads to, for a panic.
    fn asked_by_place(&self, r: Ref) -> Option<usize> {
        match rk(r) {
            ADDR | LOC => Some(ri(r)),
            TMP if r != NOREF && self.b.insts[ri(r)].x & CROSS != 0 => Some(cross(self.b, ri(r))),
            _ => None,
        }
    }
    /// The drop flags in a list of parts at `x`.
    fn flags_of(&self, x: usize) -> impl Iterator<Item = usize> + '_ {
        let l = &self.b.extra[x + 1..x + 1 + 2 * self.b.extra[x] as usize];
        l.chunks(2)
            .map(|c| c[1])
            .filter(|f| *f != ST_LIVE && *f != ST_DEAD)
            .map(|f| f as usize)
    }
    fn asked_by_node(&self, n: u32) -> Vec<usize> {
        let n = self.b.nodes[n as usize];
        // As `Cg::node`: of something that needs no drop as this instance has it, nobody wants to know.
        let is_asked = n.x & (N_STATE | N_TO) != 0 || self.g.needs_drop(res(self.g, self.b.ltres, n.ty));
        if !is_asked {
            return vec![];
        }
        let place = if n.x & N_ENV != 0 {
            Some(0)
        } else {
            self.asked_by_place(n.p)
        };
        let mut l: Vec<usize> = place.into_iter().collect();
        match n.x & 255 {
            x if x == DF_FLAG as u32 => l.push(n.b as usize),
            x if x == DF_OPEN as u32 => l.extend(self.flags_of(n.b as usize)),
            _ => {}
        }
        l
    }
    /// The same for a `DROP` in pieces.
    fn asked_by_drop(&self, i: Inst) -> Vec<usize> {
        self.asked_by_place(i.a)
            .into_iter()
            .chain(self.flags_of(i.b as usize))
            .collect()
    }
    pub fn call_of(&mut self, callee: Callee, arguments: Vec<Value>, note: Option<o::Note>) {
        let seen = self.seen_by(note);
        self.step(Effect::Call { callee, arguments, room: None, results: vec![], note, seen, is_quiet: false });
    }
    /// A panic if `bad`. `x` and `y`: what the message may tell.
    fn check(&mut self, bad: Value, by_zero: bool, x: Value, y: Value) {
        let (block, next) = (self.to.f.block(), self.to.f.block());
        self.branch(bad, block, next);
        self.at = block;
        let told = self.told(self.now);
        let with_values = matches!(told, Some(pn::INDEX..=pn::ORDER | pn::ALIGN | pn::ENUM));
        let site = told.map(|_| self.now as u32 | if by_zero { BY0 } else { 0 });
        let l = [x, y];
        self.panics(site, if with_values { &l } else { &[] });
        self.at = next;
    }
    /// Calls the panic routine.
    fn panics(&mut self, site: Option<u32>, l: &[Value]) {
        let arguments = l.iter().map(|v| self.turn(*v, Type::I64)).collect();
        let callee = Callee::Symbol(self.symbol(RPANIC));
        let note = self.note(site, None);
        self.call_of(callee, arguments, note);
        self.end(End::Unreachable);
    }

    // ---- enums
    fn tag(&mut self, k: u8, p: o::Place) -> Value {
        let v = self.load(k & 15, p);
        if k & (BOTHW | MIXW) == 0 {
            return v;
        }
        let mut high = self.load(KPTR, behind(p, 8));
        if k & BOTHW != 0 {
            return self.binary(Binary::Or, v, high);
        }
        let mut v = self.binary(Binary::Xor, v, high);
        for n in [7, 12] {
            let by = self.number(Type::I64, n);
            high = self.binary(Binary::ShrUnsigned, high, by);
            v = self.binary(Binary::Xor, v, high);
        }
        v
    }
    /// Is `v`, of kind `k`, one of the `n` values from `from` on, or `not`?
    fn among(&mut self, k: u8, v: Value, from: i64, n: u32, not: bool) -> Value {
        let t = self.type_of(v);
        let c = self.number(t, wrap(from, k & 15));
        if n == 1 {
            return self.compare(if not { Compare::NotEqual } else { Compare::Equal }, v, c);
        }
        let d = self.binary(Binary::Sub, v, c);
        let d = self.extend(d, k & 3);
        let n = self.number(t, n as i64);
        if not {
            self.compare(Compare::LessEqualUnsigned, n, d)
        } else {
            self.compare(Compare::LessUnsigned, d, n)
        }
    }
    pub fn is_variant(&mut self, t: Ty, v: u32, p: o::Place) -> Value {
        match self.g.is_variant(t, v) {
            Is::Always => self.number(Type::BOOL, 1),
            Is::Never => self.number(Type::BOOL, 0),
            is @ (Is::In(at, k, from, n) | Is::Out(at, k, from, n)) => {
                let v = self.tag(k, behind(p, at as i32));
                self.among(k, v, from, n, matches!(is, Is::Out(..)))
            }
        }
    }
    fn discriminant(&mut self, t: Ty, p: o::Place) -> Value {
        let g = self.g;
        if g.no_enum(t) {
            return self.number(Type::I64, 0);
        }
        let e = g.enc(t);
        if e.one != NONE {
            let variants = g.adt(t).expect("it is an enum").variants;
            return self.number(Type::I64, g.disc((variants + e.one) as usize));
        }
        let v = self.tag(e.kind, behind(p, e.off as i32));
        if e.big == NONE {
            return if self.type_of(v) == Type::I64 {
                v
            } else {
                let how = if e.kind & 4 != 0 {
                    Convert::SignExtend
                } else {
                    Convert::ZeroExtend
                };
                self.convert(how, Type::I64, v)
            };
        }
        let c = self.among(e.kind, v, e.start, e.n, false);
        let some = if e.n == 1 {
            self.number(Type::I64, e.from as i64)
        } else {
            let t = self.type_of(v);
            let start = self.number(t, wrap(e.start, e.kind & 15));
            let d = self.binary(Binary::Sub, v, start);
            let d = self.extend(d, e.kind & 3);
            let d = self.turn(d, Type::I64);
            let from = self.number(Type::I64, e.from as i64);
            self.binary(Binary::Add, d, from)
        };
        let big = self.number(Type::I64, e.big as i64);
        self.select(c, some, big)
    }

    // ---- arithmetic
    /// Brings the low bits of `v` into the form in which values of kind `k` are held.
    pub fn extend(&mut self, v: Value, k: u8) -> Value {
        if k & 3 > 1 {
            return v;
        }
        let v = self.turn(v, exact(k));
        self.widen(v, k)
    }
    fn widen(&mut self, v: Value, k: u8) -> Value {
        if k & 3 > 1 {
            return v;
        }
        self.convert(
            if k & 4 != 0 {
                Convert::SignExtend
            } else {
                Convert::ZeroExtend
            },
            Type::I32,
            v,
        )
    }
    /// Is `a op b`, for `op` of `EQ` to `GE`?
    fn relation(&mut self, op: u8, signed: bool, a: Value, b: Value) -> Value {
        use Compare::*;
        let (less, less_equal) = if signed {
            (LessSigned, LessEqualSigned)
        } else {
            (LessUnsigned, LessEqualUnsigned)
        };
        match op {
            op::EQ => self.compare(Equal, a, b),
            op::NE => self.compare(NotEqual, a, b),
            op::LT => self.compare(less, a, b),
            op::GT => self.compare(less, b, a),
            op::LE => self.compare(less_equal, a, b),
            _ => self.compare(less_equal, b, a),
        }
    }
    fn cast(&mut self, x: Ref, from: u8, to: u8) -> Value {
        let v = self.value(x, holds(from));
        let t = holds(to);
        match (from & FL != 0, to & FL != 0) {
            (false, false) if to & 3 < 2 => {
                if to & 3 <= from & 3 || from & 4 != 0 && to & 4 == 0 {
                    self.extend(v, to)
                } else {
                    v
                }
            }
            (false, false) if to & 3 == 3 && from & 3 != 3 => self.convert(
                if from & 4 != 0 {
                    Convert::SignExtend
                } else {
                    Convert::ZeroExtend
                },
                t,
                v,
            ),
            (false, false) => self.turn(v, t),
            (false, true) => {
                let signed = from & 4 != 0 || from & 3 < 2;
                self.convert(
                    if signed {
                        Convert::SignedToFloat
                    } else {
                        Convert::UnsignedToFloat
                    },
                    t,
                    v,
                )
            }
            (true, true) if self.type_of(v) != t => self.convert(Convert::FloatToFloat, t, v),
            (true, true) => v,
            (true, false) => {
                let how = if to & 4 != 0 {
                    Convert::FloatToSigned
                } else {
                    Convert::FloatToUnsigned
                };
                let v = self.convert(how, exact(to), v);
                self.widen(v, to)
            }
        }
    }
    fn float(&mut self, i: usize, k: u8) -> Res<Held> {
        let ins = self.b.insts[i];
        let t = holds(k);
        if ins.op == op::FCONST {
            let v = self.b.cval(if k == KF32 { ins.b } else { ins.a }).expect("it is a constant");
            return Ok(Held::Value(self.number(t, v)));
        }
        let x = self.value(ins.a, t);
        let unary = |s: &mut Self, o| Ok(Held::Value(s.pure(Pure::Unary(o, x))));
        match ins.op {
            // From an integer: `value` has done it.
            op::BITS => return Ok(Held::Value(x)),
            op::NEG => return unary(self, Unary::FloatNeg),
            op::UN => {
                return match ins.b {
                    un::SQRT => unary(self, Unary::Sqrt),
                    un::ABS => unary(self, Unary::FloatAbs),
                    un::FLOOR => unary(self, Unary::Floor),
                    un::CEIL => unary(self, Unary::Ceil),
                    un::TRUNC => unary(self, Unary::CutOff),
                    un::RINT => unary(self, Unary::Nearest),
                    _ => Err(NotYet("an operation on floats")),
                }
            }
            _ => {}
        }
        let y = self.value(ins.b, t);
        Ok(match ins.op {
            op::EQ => Held::Truth(self.compare(Compare::FloatEqual, x, y)),
            op::NE => Held::Truth(self.compare(Compare::FloatNotEqual, x, y)),
            op::LT => Held::Truth(self.compare(Compare::FloatLess, x, y)),
            op::GT => Held::Truth(self.compare(Compare::FloatLess, y, x)),
            op::LE => Held::Truth(self.compare(Compare::FloatLessEqual, x, y)),
            op::GE => Held::Truth(self.compare(Compare::FloatLessEqual, y, x)),
            op::ADD | op::WADD => Held::Value(self.binary(Binary::FloatAdd, x, y)),
            op::SUB | op::WSUB => Held::Value(self.binary(Binary::FloatSub, x, y)),
            op::MUL | op::WMUL => Held::Value(self.binary(Binary::FloatMul, x, y)),
            op::DIV => Held::Value(self.binary(Binary::FloatDiv, x, y)),
            _ => return Err(NotYet("an operation on floats")),
        })
    }
    fn element(&mut self, ins: Inst) -> Held {
        let bytes = self.g.layout(res(self.g, self.b.ltres, ins.ty)).size;
        let p = self.place(ins.a);
        if let Some(c) = self.b.cval(ins.b) {
            let by = c.wrapping_mul(bytes as i64);
            if (0..1 << 30).contains(&by) {
                return Held::Place(behind(p, by as i32));
            }
        }
        let n = self.value(ins.b, Type::I64);
        let n = if bytes.is_power_of_two() {
            let by = self.number(Type::I64, bytes.trailing_zeros() as i64);
            self.binary(Binary::Shl, n, by)
        } else {
            let by = self.number(Type::I64, bytes as i64);
            self.binary(Binary::Mul, n, by)
        };
        // The offset comes last, where an address may have it.
        let base = self.binary(Binary::Add, p.base, n);
        Held::Place(o::Place { base, ..p })
    }
    /// `x op y` with a check that it fits.
    fn checked(&mut self, op: u8, k: u8, x: Value, y: Value) -> Res<Value> {
        let t = holds(k);
        let signed = k & 4 != 0;
        let wrapping = match op {
            op::ADD => Binary::Add,
            op::SUB => Binary::Sub,
            _ => Binary::Mul,
        };
        let v = self.binary(wrapping, x, y);
        let bad = if k & 3 < 2 {
            // There is room for all of it in 32 bits.
            let whole = self.extend(v, k);
            self.compare(Compare::NotEqual, whole, v)
        } else {
            match (op, signed) {
                (op::ADD, false) => self.compare(Compare::LessUnsigned, v, x),
                (op::SUB, false) => self.compare(Compare::LessUnsigned, x, y),
                (op::ADD | op::SUB, true) => {
                    // Its sign is another one than both of these say.
                    let a = self.binary(Binary::Xor, v, x);
                    let b = if op == op::ADD { v } else { x };
                    let b = self.binary(Binary::Xor, b, y);
                    let both = self.binary(Binary::And, a, b);
                    let zero = self.number(t, 0);
                    self.compare(Compare::LessSigned, both, zero)
                }
                (_, _) if t == Type::I32 => {
                    let how = if signed {
                        Convert::SignExtend
                    } else {
                        Convert::ZeroExtend
                    };
                    let (a, b) = (self.convert(how, Type::I64, x), self.convert(how, Type::I64, y));
                    let wide = self.binary(Binary::Mul, a, b);
                    let v = self.convert(how, Type::I64, v);
                    self.compare(Compare::NotEqual, wide, v)
                }
                (_, false) => {
                    let high = self.binary(Binary::MulHighUnsigned, x, y);
                    let zero = self.number(t, 0);
                    self.compare(Compare::NotEqual, high, zero)
                }
                _ => return Err(NotYet("a checked product of two i64")),
            }
        };
        self.check(bad, false, x, y);
        Ok(v)
    }
    fn divide(&mut self, ins: Inst, k: u8) -> Value {
        let t = holds(k);
        let signed = k & 4 != 0;
        let (n, m) = (self.value(ins.a, t), self.value(ins.b, t));
        let c = self.b.cval(ins.b);
        if c.is_none() || c == Some(0) {
            let zero = self.number(t, 0);
            let bad = self.compare(Compare::Equal, m, zero);
            self.check(bad, true, n, m);
        }
        if signed && (c.is_none() || c == Some(-1)) {
            let (all, least) = (self.number(t, -1), self.least(k));
            let a = self.compare(Compare::Equal, m, all);
            let b = self.compare(Compare::Equal, n, least);
            let bad = self.binary(Binary::And, a, b);
            self.check(bad, false, n, m);
        }
        let how = match (ins.op, signed) {
            (op::DIV, true) => o::Division::Signed,
            (op::DIV, _) => o::Division::Unsigned,
            (_, true) => o::Division::RemSigned,
            _ => o::Division::RemUnsigned,
        };
        self.one(Effect::Divide(how, n, m))
    }
    /// The smallest number of kind `k`, a signed one.
    fn least(&mut self, k: u8) -> Value {
        self.number(holds(k), wrap(1 << ((8i64 << (k & 3)) - 1), k))
    }
    fn shift(&mut self, ins: Inst, k: u8, is_unchecked: bool) -> Value {
        let (t, bits) = (holds(k), 8i64 << (k & 3));
        let n = self.value(ins.a, t);
        let c = self.b.cval(ins.b).map(|v| if is_unchecked { v & (bits - 1) } else { v });
        let by = match c {
            Some(v) if (0..bits).contains(&v) => self.number(t, v),
            _ => {
                let m = self.get(ins.b);
                let m = self.plain(m);
                let from = self.type_of(m);
                if self.b.below(ins.b, bits as u32) {
                    self.turn(m, t)
                } else if is_unchecked {
                    let mask = self.number(from, bits - 1);
                    let m = self.binary(Binary::And, m, mask);
                    self.turn(m, t)
                } else {
                    let most = self.number(from, bits);
                    let bad = self.compare(Compare::LessEqualUnsigned, most, m);
                    self.check(bad, false, n, m);
                    self.turn(m, t)
                }
            }
        };
        if ins.op == op::SHL {
            let v = self.binary(Binary::Shl, n, by);
            self.extend(v, k)
        } else {
            self.binary(
                if k & 4 != 0 {
                    Binary::ShrSigned
                } else {
                    Binary::ShrUnsigned
                },
                n,
                by,
            )
        }
    }
    /// An instruction that gives a value.
    fn gives(&mut self, i: usize) -> Res<Held> {
        let (g, b) = (self.g, self.b);
        let mut ins = b.insts[i];
        let (x, y) = (ins.a, ins.b);
        match ins.op {
            op::PADD => return Ok(Held::Place(behind(self.place(x), y as i32))),
            op::FIELD => {
                let by = g.field_off(res(g, b.ltres, ins.ty), y) as i32;
                return Ok(Held::Place(behind(self.place(x), by)));
            }
            op::ELEM => return Ok(self.element(ins)),
            _ => {}
        }
        let k = self.cg.k(g, b, ins.ty);
        if k == KF16 {
            return Err(NotYet("f16"));
        }
        if ins.op == op::CAST {
            let from = self.cg.k(g, b, Ty::of_bits(y));
            if from == KF16 {
                return Err(NotYet("f16"));
            }
            return Ok(Held::Value(self.cast(x, from, k)));
        }
        if ins.op == op::LOAD {
            // A drop flag: they have an address in the IR, but nobody else knows it.
            if let (ADDR, Some(&Home::Variable(v, _))) = (rk(x), self.homes.get(ri(x))) {
                return Ok(Held::Value(self.to.read(self.at, v)));
            }
            let p = behind(self.place(x), y as i32);
            return Ok(Held::Value(self.load(k, p)));
        }
        if k & FL != 0 {
            return self.float(i, k);
        }
        let t = holds(k);
        let signed = k & 4 != 0;
        let is_unchecked = b.nochk(g);
        if is_unchecked {
            ins.op = wraps(ins.op);
        }
        let two = |s: &mut Self, op| {
            let (n, m) = (s.value(x, t), s.value(y, t));
            s.binary(op, n, m)
        };
        Ok(Held::Value(match ins.op {
            op::EQ..=op::GE => {
                let (n, m) = (self.value(x, t), self.value(y, t));
                return Ok(Held::Truth(self.relation(ins.op, signed, n, m)));
            }
            op::WNEG | op::NEG => {
                let n = self.value(x, t);
                if ins.op == op::NEG {
                    let least = self.least(k);
                    let bad = self.compare(Compare::Equal, n, least);
                    self.check(bad, false, n, n);
                }
                let zero = self.number(t, 0);
                let v = self.binary(Binary::Sub, zero, n);
                self.extend(v, k)
            }
            op::NOT => {
                let n = self.value(x, t);
                let is_bool = res(g, b.ltres, ins.ty) == t::BOOL;
                let mask = self.number(t, if is_bool { 1 } else { -1 });
                let v = self.binary(Binary::Xor, n, mask);
                if is_bool {
                    v
                } else {
                    self.extend(v, k)
                }
            }
            op::AND => two(self, Binary::And),
            op::OR => two(self, Binary::Or),
            op::XOR => two(self, Binary::Xor),
            op::WADD | op::WSUB | op::WMUL => {
                let v = two(
                    self,
                    match ins.op {
                        op::WADD => Binary::Add,
                        op::WSUB => Binary::Sub,
                        _ => Binary::Mul,
                    },
                );
                self.extend(v, k)
            }
            op::ADD | op::SUB | op::MUL => {
                let (n, m) = (self.value(x, t), self.value(y, t));
                self.checked(ins.op, k, n, m)?
            }
            op::DIV | op::REM => self.divide(ins, k),
            op::SHL | op::SHR => self.shift(ins, k, is_unchecked),
            op::ALOAD | op::ASTORE | op::AXCHG | op::AADD | op::ACAS => {
                let p = self.place(x);
                let small = |s: &mut Self, r| {
                    let v = s.value(r, t);
                    s.turn(v, exact(k))
                };
                let what = match ins.op {
                    op::ALOAD => Atomic::Load,
                    op::ASTORE => Atomic::Store(small(self, y)),
                    op::AXCHG => Atomic::Swap(small(self, y)),
                    op::AADD => Atomic::Add(small(self, y)),
                    _ => {
                        let l = [b.extra[y as usize], b.extra[y as usize + 1]];
                        let [old, new] = l.map(|r| small(self, r));
                        Atomic::Exchange(old, new)
                    }
                };
                match self.step(Effect::Atomic(exact(k), p, what))[..] {
                    [v] => self.widen(v, k),
                    _ => return Ok(Held::Nothing),
                }
            }
            op::UN => {
                let n = self.value(x, t);
                self.pure(Pure::Unary(
                    match y {
                        un::CTPOP => Unary::CountOnes,
                        un::CLZ => Unary::LeadingZeros,
                        un::CTZ => Unary::TrailingZeros,
                        un::BSWAP => Unary::SwapBytes,
                        _ => return Err(NotYet("an operation on bits")),
                    },
                    n,
                ))
            }
            op::ROR => two(self, Binary::RotateRight),
            op::BITS => {
                // From a float of as many bits.
                let v = self.get(x);
                let v = self.plain(v);
                self.turn(v, t)
            }
            op::UMULH => {
                let (n, m) = (self.value(x, Type::I64), self.value(y, Type::I64));
                self.binary(Binary::MulHighUnsigned, n, m)
            }
            _ => return Err(NotYet("an instruction that is not known here")),
        }))
    }
    /// Of what has no value there is nothing to write.
    fn is_unset(&self, v: Ref) -> bool {
        let (g, b) = (self.g, self.b);
        rk(v) == TMP && b.insts[ri(v)].op == op::ACADDR && {
            let k = b.insts[ri(v)];
            let o = crate::ceval::obj(g, crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))));
            let o = g.ob(o as usize);
            o.unset.first().is_some_and(|r| *r == (0, o.bytes.len() as u32))
        }
    }
    fn fill(&mut self, i: usize) {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let e = ins.a as usize;
        let l = g.layout(res(g, b.ltres, ins.ty));
        let (by, val, n) =
            (b.extra[e + 1] as i32, b.extra[e + 2], g.flen(b.ltres, Len::of_bits(b.extra[e + 3]), l.size));
        if l.size == 0 || n == 0 || self.is_unset(val) {
            return;
        }
        let to = behind(self.place(b.extra[e]), by);
        let from_memory = ins.x != 0 || l.kind == 0;
        if from_memory && !(ins.x != 0 && matches!(l.size, 1 | 2 | 4 | 8)) {
            let from = self.place(val);
            if n == 1 {
                return self.copy(to, from, l.size);
            }
            return self.each(to, l.size, n, |t, p| t.copy(p, from, l.size));
        }
        let kind = if from_memory {
            8 | l.size.trailing_zeros() as u8
        } else {
            l.kind
        };
        let v = if from_memory {
            let p = self.place(val);
            self.load(kind, p)
        } else {
            self.value(val, holds(kind))
        };
        // The same, eight bytes at a time.
        let bytes = n as u64 * l.size as u64;
        let mut whole = self.turn(v, Type::I64);
        let bits = 8 * l.size as i64;
        if bits < 64 {
            let mask = self.number(Type::I64, (1i64 << bits) - 1);
            let times = self.number(Type::I64, (u64::MAX / ((1u64 << bits) - 1)) as i64);
            whole = self.binary(Binary::And, whole, mask);
            whole = self.binary(Binary::Mul, whole, times);
        }
        let words = bytes / 8;
        if words <= 16 {
            for w in 0..words as i32 {
                self.step(Effect::Store(behind(to, 8 * w), whole));
            }
        } else {
            self.each(to, 8, words as u32, |t, p| {
                t.step(Effect::Store(p, whole));
            });
        }
        let mut done = 8 * words as i32;
        for k in [KPTR - 1, KPTR - 2, KPTR - 3] {
            let size = 1u64 << (k & 3);
            if bytes & size != 0 {
                self.store(k, whole, behind(to, done));
                done += size as i32;
            }
        }
    }
    /// Does `f` with each of `n` places of `bytes` bytes from `to` on.
    fn each(&mut self, to: o::Place, bytes: u32, n: u32, f: impl FnOnce(&mut Self, o::Place)) {
        self.count(n as i64, |t, i| {
            let z = t.number(Type::I64, bytes as i64);
            let by = t.binary(Binary::Mul, i, z);
            let base = t.binary(Binary::Add, to.base, by);
            f(t, o::Place { base, ..to });
        });
    }

    // ---- a whole body
    /// The type of each local that has none: that of the instructions whose values it keeps.
    fn untyped(&self) -> Vec<Option<Type>> {
        let (g, b) = (self.g, self.b);
        let mut kept: Vec<Option<Type>> = vec![None; b.locals.len()];
        for (i, ins) in b.insts.iter().enumerate() {
            if ins.x & CROSS == 0 || ins.uses == 0 || matches!(ins.op, op::STORE | op::SET) {
                continue;
            }
            let l = cross(b, i);
            if b.locals.get(l).is_none_or(|l| l.ty != Ty::NONE) {
                continue;
            }
            let t = match ins.op {
                op::EQ..=op::GE | op::ISVAR => Type::I32,
                op::PADD | op::FIELD | op::ELEM | op::RET2 | op::DISC | op::ACADDR | op::FNADDR | op::PICK => Type::I64,
                op::THREAD | op::SIZEOF | op::UMULH | op::ACONST => Type::I64,
                _ => match self.cg.k(g, b, ins.ty) {
                    0 => Type::I64,
                    k => holds(k),
                },
            };
            kept[l] = Some(match kept[l] {
                Some(x) if x != t => Type::I64,
                _ => t,
            });
        }
        // Those that something else sets, too.
        for ins in b.insts.iter().filter(|i| i.op == op::SET) {
            if b.locals[ins.a as usize].ty == Ty::NONE {
                kept[ins.a as usize] = None;
            }
        }
        kept
    }
    /// Which locals a panic asks for.
    fn asked(&self) -> Vec<bool> {
        let b = self.b;
        let mut l = vec![false; b.locals.len()];
        if !self.g.unwind {
            return l;
        }
        let nodes = (0..b.nodes.len() as u32).flat_map(|n| self.asked_by_node(n));
        let drops = b.insts.iter().filter(|i| i.op == op::DROP && i.x & DF_OPEN != 0);
        nodes
            .chain(drops.flat_map(|i| self.asked_by_drop(*i)))
            .for_each(|x| l[x] = true);
        l
    }
    fn find_homes(&mut self) -> Res<()> {
        let (g, b) = (self.g, self.b);
        let asked = self.asked();
        self.cg.kinds.clear();
        self.cg.kinds.resize(b.locals.len(), KPTR);
        let kept = self.untyped();
        // The second of a pair lies behind the first.
        let mut pair: Option<(o::Place, o::Slot, u32)> = None;
        for (i, l) in b.locals.iter().enumerate() {
            if l.end == 0 && l.weight == 0 && pair.is_none() && !asked[i] {
                continue;
            }
            let t = if l.ty == Ty::NONE {
                None
            } else {
                Some(res(g, b.ltres, l.ty))
            };
            let lay = t.map_or(Layout { size: 8, lg: 3, kind: KPTR }, |t| g.layout(t));
            if lay.kind == KF16 {
                return Err(NotYet("f16"));
            }
            if lay.kind != 0 {
                self.cg.kinds[i] = lay.kind;
            }
            if l.flags & DFLAG != 0 {
                self.cg.kinds[i] = 8;
                if asked[i] && t.is_none_or(|t| g.needs_drop(t)) {
                    self.homes[i] = Home::Memory(self.frame(1, 1, Some(i)).0);
                } else if t.is_none_or(|t| g.needs_drop(t)) {
                    self.homes[i] = Home::Variable(self.to.variable(Type::I32), Type::I32);
                }
                continue;
            }
            if l.flags & MEM == 0 && pair.is_none() && !asked[i] {
                let t = if t.is_none() {
                    kept[i].unwrap_or(Type::I64)
                } else {
                    holds(self.cg.kinds[i])
                };
                self.homes[i] = Home::Variable(self.to.variable(t), t);
                continue;
            }
            let (bytes, align) = if lay.kind == 0 { (lay.size, lay.align()) } else { (8, 8) };
            let is_pair = l.flags & PAIR != 0;
            if let Some((p, slot, first)) = pair.take() {
                if first != 8 || bytes != 8 || is_pair {
                    return Err(NotYet("a pair of locals that are no words"));
                }
                self.homes[i] = Home::Memory(behind(p, 8));
                self.seen.extend(asked[i].then_some((i, slot, 8)));
                continue;
            }
            let room = bytes + if is_pair { 8 } else { 0 };
            if asked[i] && align > 16 {
                return Err(NotYet("something to drop that is aligned to more than 16"));
            }
            let (p, slot) = self.frame(room, align, asked[i].then_some(i));
            self.homes[i] = Home::Memory(p);
            pair = is_pair.then_some((p, slot, bytes));
        }
        Ok(())
    }
    /// A new place in the frame, for local `of` if a panic asks for that.
    pub fn frame(&mut self, bytes: u32, align: u32, of: Option<usize>) -> (o::Place, o::Slot) {
        let slot = self.to.f.slots.push(o::SlotData::new(bytes, align));
        self.seen.extend(of.map(|l| (l, slot, 0)));
        let base = self.pure(Pure::SlotAddress(slot, 0));
        (there(base), slot)
    }
    /// How each parameter reaches its local.
    fn begin(&mut self) -> Res<()> {
        let (g, b) = (self.g, self.b);
        if b.cabi {
            return self.begin_c();
        }
        let registers = |i: &Inst| match i.op {
            op::RET => (i.a != NOREF) as usize + (i.b != NOREF) as usize,
            op::RETG => {
                let t = g.inner(res(g, b.ltres, i.ty));
                if mods(t) != 0 && g.is_fat(t) {
                    2
                } else {
                    (g.layout(t).kind != 0) as usize
                }
            }
            _ => 0,
        };
        let is_main = self.is_main && b.ret == t::UNIT;
        self.returns = b.insts.iter().map(registers).max().unwrap_or(0).max(is_main as usize);
        self.find_homes()?;
        let mut incoming = vec![];
        for p in b.params {
            let l = &b.locals[(p & 0x3fff_ffff) as usize];
            let k = if p >> 30 == PM_REG && l.ty == Ty::NONE {
                KPTR
            } else {
                let t = res(g, b.ltres, l.ty);
                let t = if p >> 30 == PM_REG { t } else { g.inner(t) };
                match p >> 30 {
                    PM_REG => g.layout(t).kind,
                    PM_LO if !g.is_fat(t) => g.layout(t).kind,
                    _ => KPTR,
                }
            };
            let v = self.to.f.parameter(self.at, if k == 0 { Type::I64 } else { holds(k) });
            let promise = match p >> 30 {
                PM_REG | PM_LO if l.ty != Ty::NONE => promise(g, res(g, b.ltres, l.ty)),
                _ => o::Promise::None,
            };
            self.to.f.promises.push(promise);
            incoming.push((*p, k, v));
        }
        if b.sret != NOREF {
            let v = self.to.f.parameter(self.at, Type::PTR);
            self.to.f.has_room = true;
            self.set_local(ri(b.sret), v);
        }
        for (p, k, v) in incoming {
            let l = (p & 0x3fff_ffff) as usize;
            match (p >> 30, self.homes[l]) {
                (_, Home::Nowhere) => {}
                (PM_REG, _) => self.set_local(l, v),
                (PM_LO, Home::Memory(m)) => self.store(k, v, m),
                (PM_HI, Home::Memory(m)) => self.store(KPTR, v, behind(m, 8)),
                // What comes by its address is ours: whoever calls has made a copy, if somebody still needs it.
                (_, Home::Memory(_)) => {
                    self.homes[l] = Home::Memory(there(v));
                    if let Some(k) = self.seen.iter().position(|x| x.0 == l) {
                        // For a panic it is enough to know where it lies.
                        let slot = self.seen[k].1;
                        self.seen[k].2 = NONE;
                        self.to.f.slots[slot] = o::SlotData::new(8, 8);
                        let place = self.pure(Pure::SlotAddress(slot, 0));
                        self.step(Effect::Store(there(place), v));
                    }
                }
                _ => return Err(NotYet("a parameter that is not in memory")),
            }
        }
        Ok(())
    }
    /// The same for a fn that C calls.
    fn begin_c(&mut self) -> Res<()> {
        let (g, b) = (self.g, self.b);
        if b.params.last().is_some_and(|l| l & REST != 0) {
            return Err(NotYet("a variadic fn"));
        }
        let ps: Vec<Ty> = b.params.iter().map(|l| res(g, b.ltres, b.locals[*l as usize].ty)).collect();
        let s = cabi::classify(g, &ps, res(g, b.ltres, b.ret));
        super::calls::only_numbers(&s)?;
        self.returns = (s.ret.by != cabi::By::None) as usize;
        self.find_homes()?;
        if s.ret.by == cabi::By::Ref {
            let v = self.to.f.parameter(self.at, Type::PTR);
            self.set_local(ri(b.sret), v);
        }
        let taken = |a: &&(&cabi::Pass, &u32)| a.0.by != cabi::By::None;
        let l: Vec<_> = s.args.iter().zip(b.params).collect();
        let l: Vec<_> = l.iter().filter(taken).map(|(a, l)| (*a, **l as usize)).collect();
        let types = |a: &cabi::Pass| {
            if a.by == cabi::By::Ref {
                Type::I64
            } else {
                holds(a.lay.kind)
            }
        };
        let values: Vec<Value> = l.iter().map(|(a, _)| self.to.f.parameter(self.at, types(a))).collect();
        for ((a, l), v) in l.into_iter().zip(values) {
            match (a.by, self.homes[l]) {
                (cabi::By::Val, _) => {
                    let v = self.extend(v, a.lay.kind);
                    self.set_local(l, v);
                }
                (_, Home::Memory(m)) => self.copy(m, there(v), a.lay.size),
                _ => {}
            }
        }
        Ok(())
    }
    /// Gives `l` back, as many as all ways out do.
    fn give(&mut self, mut l: Vec<Value>) {
        while l.len() < self.returns {
            l.push(self.number(Type::I64, 0));
        }
        l.truncate(self.returns);
        self.end(End::Return(l));
    }
    fn returned(&mut self, ins: Inst) -> Res<()> {
        let (g, b) = (self.g, self.b);
        if ins.op == op::RET {
            let mut l = vec![];
            for r in [ins.a, ins.b].into_iter().filter(|r| *r != NOREF) {
                let v = self.get(r);
                l.push(self.plain(v));
            }
            self.give(l);
            return Ok(());
        }
        let t = g.inner(res(g, b.ltres, ins.ty));
        let l = g.layout(t);
        let p = self.place(ins.a);
        if mods(t) != 0 && g.is_fat(t) {
            let l = vec![self.load(KPTR, p), self.load(KPTR, behind(p, 8))];
            self.give(l);
        } else if l.kind != 0 {
            let v = self.load(l.kind, p);
            self.give(vec![v]);
        } else if g.is_unit(t) {
            self.give(vec![]);
        } else {
            let to = self.place(ins.b);
            self.copy(to, p, l.size);
            // C wants to have the address back.
            let l = if b.cabi { vec![self.address(to)] } else { vec![] };
            self.give(l);
        }
        Ok(())
    }
    /// The `SET`s behind a `WHEN` at `i`. Gives the last of them.
    fn when(&mut self, mut i: usize) -> usize {
        let b = self.b;
        let c = self.get(b.insts[i].a);
        let c = self.truth(c);
        while let Some(x) = b.insts.get(i + 1).filter(|x| x.op == op::SET && x.x != 0) {
            i += 1;
            let l = x.a as usize;
            let t = self.type_of_local(l);
            let (v, old) = (self.value(x.b, t), self.local(l));
            let old = self.turn(old, t);
            let v = if x.x == crate::inline::select::UNLESS {
                self.select(c, old, v)
            } else {
                self.select(c, v, old)
            };
            self.set_local(l, v);
        }
        i
    }
    fn type_of_local(&self, l: usize) -> Type {
        match self.homes[l] {
            Home::Variable(_, t) => t,
            _ => holds(self.cg.kinds[l]),
        }
    }
    fn all(&mut self) -> Res<()> {
        self.begin()?;
        for (i, l) in self.b.locals.iter().enumerate() {
            if l.flags & DFLAG != 0 && l.depth != 0 {
                let v = self.number(Type::I32, (l.depth != 1) as i64);
                self.set_local(i, v);
            }
        }
        let mut i = 0;
        while i < self.b.insts.len() {
            self.now = i;
            while self.b.due.get(self.due).is_some_and(|d| d.0 as usize <= i) {
                self.due += 1;
            }
            if !self.is_dead || self.b.insts[i].op == op::LABEL {
                i = self.instruction(i)?;
            }
            i += 1;
        }
        Ok(())
    }
    /// Gives the last one that it has done.
    fn instruction(&mut self, i: usize) -> Res<usize> {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let is_pure = matches!(ins.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST | op::FCONST
            | op::UMULH | op::ISVAR | op::DISC | op::PICK | op::UN | op::ROR | op::BITS | op::FNADDR
            | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT | op::WNEG);
        if ins.uses == 0 && is_pure {
            return Ok(i);
        }
        match ins.op {
            op::LABEL => {
                let (l, block) = self.label(ins.a);
                let is_there = self.labels[l].is_some_and(|x| x.1);
                // Several labels may stand for one, which is where the last of them is.
                if ins.a as usize == l || !is_there {
                    if is_there {
                        return Err(NotYet("a label in two places"));
                    }
                    if !self.is_dead {
                        self.go_to(block);
                    }
                    self.labels[l] = Some((block, true));
                    self.at = block;
                    self.is_dead = false;
                } else if self.is_dead {
                    return Err(NotYet("a label in two places"));
                }
            }
            op::JMP => {
                let to = self.label(ins.a).1;
                self.go_to(to);
                self.is_dead = true;
            }
            op::BRT | op::BRF => {
                let c = self.get(ins.a);
                let c = self.truth(c);
                let to = self.label(ins.b).1;
                match self.to.f.constant(c) {
                    Some(c) => {
                        if (c != 0) == (ins.op == op::BRT) {
                            self.go_to(to);
                            self.is_dead = true;
                        }
                    }
                    None => {
                        let next = self.to.f.block();
                        let (yes, no) = if ins.op == op::BRT { (to, next) } else { (next, to) };
                        self.branch(c, yes, no);
                        self.at = next;
                    }
                }
            }
            op::TRAP => {
                if (ins.a, ins.b) == (0, 1) {
                    self.end(End::Unreachable);
                } else {
                    let site = self.told(i).map(|_| i as u32);
                    self.panics(site, &[]);
                }
                self.is_dead = true;
            }
            op::RET | op::RETG => {
                self.returned(ins)?;
                self.is_dead = true;
            }
            op::SIZEOF => {
                let v = self.number(Type::I64, g.about(ins.a, res(g, b.ltres, ins.ty)));
                self.set(i, Held::Value(v));
            }
            op::ACONST | op::ACADDR => {
                let v = crate::ceval::inst(g, ConstId::at(ins.a), res(g, b.ltres, Ty::of_bits(ins.b)));
                if g.kinsts[v as usize].over {
                    self.panics(None, &[]);
                    self.is_dead = true;
                } else if ins.uses != 0 {
                    let v = if ins.op == op::ACONST {
                        self.number(Type::I64, g.kinsts[v as usize].val)
                    } else {
                        self.object(crate::ceval::obj(g, v))
                    };
                    self.set(i, Held::Value(v));
                }
            }
            op::FNADDR => {
                let t = res(g, b.ltres, Ty::of_bits(ins.b));
                let v = if self.cg.measures {
                    let s = self.symbol(SOME_CODE.bits());
                    self.pure(Pure::SymbolAddress(s, 0))
                } else if ins.a != 0 {
                    self.object(g.data_of(ins.a, t, self.cg.depth + 1))
                } else {
                    let code = g.code_of(t, self.cg.depth + 1);
                    let s = self.symbol(RelocTarget::Address(code).bits());
                    self.pure(Pure::SymbolAddress(s, 0))
                };
                self.set(i, Held::Value(v));
            }
            op::PICK => {
                let k = b.insts[ri(ins.a)];
                let own = !self.cg.measures
                    && g.kinsts[crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))) as usize]
                        .holds
                        != 0;
                let v = self.value(if own { ins.b } else { ins.a }, Type::I64);
                self.set(i, Held::Value(v));
            }
            op::THREAD if ins.uses != 0 => {
                let s = self.symbol(ROBJ | ri(ins.a) as u32);
                let v = self.pure(Pure::ThreadAddress(s));
                self.set(i, Held::Value(v));
            }
            op::CALL | op::CALLG => self.call(i)?,
            op::RET2 => {
                if ins.uses != 0 {
                    let v = self.second.take().ok_or(NotYet("a second result without a call"))?;
                    self.set(i, Held::Value(v));
                }
            }
            op::WHEN => return Ok(self.when(i)),
            op::SET => {
                let l = ins.a as usize;
                let v = self.value(ins.b, self.type_of_local(l));
                self.set_local(l, v);
            }
            op::STORE => {
                let k = self.cg.k(g, b, ins.ty);
                if k == KF16 {
                    return Err(NotYet("f16"));
                }
                let v = self.value(ins.b, holds(k));
                if let (ADDR, Some(Home::Variable(..))) = (rk(ins.a), self.homes.get(ri(ins.a))) {
                    self.set_local(ri(ins.a), v);
                } else {
                    let p = behind(self.place(ins.a), ins.x as i32);
                    self.store(k, v, p);
                }
            }
            op::COPY => {
                let x = &b.extra[ins.a as usize..][..4];
                let bytes = g.layout(res(g, b.ltres, ins.ty)).size;
                let from = behind(self.place(x[2]), x[3] as i32);
                let to = behind(self.place(x[0]), x[1] as i32);
                self.copy(to, from, bytes);
            }
            op::FILL => self.fill(i),
            op::NOP | op::INITP | op::MOVEP | op::VARP | op::THREAD => {}
            op::DROP => self.drop_value(ins)?,
            op::DSET => {
                let one = [ins.a];
                let l = if ins.b == 0 {
                    &one[..]
                } else {
                    &b.extra[ins.a as usize..(ins.a + ins.b) as usize]
                };
                for l in l {
                    let v = self.number(Type::I32, (ins.x != 0) as i64);
                    self.set_local(*l as usize, v);
                }
            }
            op::CHKIDX | op::CHKLE | op::CHKNE => {
                let k = if ins.op == op::CHKNE {
                    g.layout(res(g, b.ltres, ins.ty)).kind
                } else {
                    KPTR
                };
                let (x, y) = (self.value(ins.a, holds(k)), self.value(ins.b, holds(k)));
                let bad = match ins.op {
                    op::CHKIDX => self.compare(Compare::LessEqualUnsigned, y, x),
                    op::CHKLE => self.compare(Compare::LessUnsigned, y, x),
                    _ => self.compare(Compare::Equal, x, y),
                };
                self.check(bad, false, x, y);
            }
            op::FENCE => return Err(NotYet("a fence")),
            op::HIDE => {
                let p = self.place(ins.a);
                let v = self.address(p);
                self.step(Effect::Hide(v));
            }
            op::ISVAR => {
                let p = self.place(ins.a);
                let v = self.is_variant(res(g, b.ltres, ins.ty), ins.b, p);
                self.set(i, Held::Truth(v));
            }
            op::DISC => {
                let p = self.place(ins.a);
                let v = self.discriminant(res(g, b.ltres, ins.ty), p);
                self.set(i, Held::Value(v));
            }
            op::SETVAR => {
                if let Some((at, k, v, wide)) = g.says(res(g, b.ltres, ins.ty), ins.b) {
                    let p = behind(self.place(ins.a), ins.x as i32 + at as i32);
                    let v = self.number(holds(k & 15), v);
                    self.store(k & 15, v, p);
                    if let Some(v) = wide {
                        let v = self.number(Type::I64, v);
                        self.store(KPTR, v, behind(p, 8));
                    }
                }
            }
            _ => {
                let v = self.gives(i)?;
                self.set(i, v);
            }
        }
        Ok(i)
    }
}
