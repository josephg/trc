//! What is dropped where. While a body is read, a stack says which values are due; every way out of a scope emits a
//! `DROP` for each. For values that can be moved in parts or on some paths only, `INITP` and `MOVEP` say where that
//! happens, and `elab` works out from the finished IR what is left at each `DROP`: all, nothing, or what a flag says.
//! See docs/design/drop.md. In a crate without an impl of `Drop` (`Fx::dr`), nothing of this ever happens.
use super::*;
use crate::util::{retain_from, Buckets, Settled};
fn root_of(b: &Body, mut q: u32) -> u32 {
    while b.paths[q as usize].par != NONE {
        q = b.paths[q as usize].par;
    }
    q
}
/// Which paths can a flag speak for: those of values that are moved somewhere and of which no pattern finds out what
/// parts they have.
fn by_flag(b: &Body) -> Vec<bool> {
    let (mut moved, mut known) = (vec![false; b.paths.len()], vec![true; b.paths.len()]);
    for x in &b.insts {
        match x.op {
            op::MOVEP => moved[root_of(b, x.a) as usize] = true,
            op::VARP => known[root_of(b, x.a) as usize] = false,
            _ => {}
        }
    }
    (0..b.paths.len() as u32)
        .map(|q| {
            let r = root_of(b, q) as usize;
            moved[r] && known[r]
        })
        .collect()
}
/// With no more paths than this, `elab` never lets flags speak for what is there.
const FEW: usize = 32;
/// `Sch::lim`, from the end of a `super let` until `super_let` goes on: a temporary that belongs to the statement
/// around.
const AROUND: u32 = u32::MAX - 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Own {
    Value,
    /// Argument of a call or part of an aggregate that is still being built: its by then.
    Part,
    /// What a closure captured by value, should it turn out to own that.
    Env,
    /// A temporary in a `super let` whose variables go to a `let` around: that `let` drops it at its end.
    Around,
}
/// A value due to be dropped. `path`: NONE if nothing can move it. `lim`: not a temporary of its statement but of the
/// `let` that began when the stack was this high, else `u32::MAX`. `tail`: a temporary of a statement, or of the last
/// expression of a block, which began at that height: a jump drops it before what is below, after what is above.
/// `cond`: such a one that may not come to be.
#[derive(Clone, Copy, PartialEq)]
pub struct Sch {
    ty: Ty,
    p: Ref,
    off: u32,
    path: u32,
    lim: u32,
    tail: u32,
    own: Own,
    cond: bool,
    // label + 1 in `cx` of the outermost labelled block around, if it is a temporary of the statement around that
    out: u32,
}
impl Sch {
    pub(super) fn own(&self) -> Own {
        self.own
    }
    pub(super) fn ty(&self) -> Ty {
        self.ty
    }
    pub(super) fn node(&self) -> Node {
        Node { ty: self.ty, p: self.p, off: self.off, x: 0, b: self.path, up: 0 }
    }
    /// By this it is dropped, the highest first.
    fn rank(&self, i: usize) -> u32 {
        if self.lim != u32::MAX {
            2 * self.lim
        } else if self.tail != u32::MAX {
            2 * self.tail + 1
        } else {
            2 * i as u32 + 2
        }
    }
}
/// What is due. The first `same` are as `note_due` last saw them: whatever changes one says so here.
#[derive(Default)]
struct Stack {
    l: Vec<Sch>,
    same: usize,
}
impl std::ops::Deref for Stack {
    type Target = [Sch];
    #[inline]
    fn deref(&self) -> &[Sch] {
        &self.l
    }
}
impl Stack {
    #[inline]
    fn push(&mut self, s: Sch) {
        self.l.push(s);
    }
    #[inline]
    fn at(&mut self, i: usize) -> &mut Sch {
        self.same = self.same.min(i);
        &mut self.l[i]
    }
    #[inline]
    fn from(&mut self, i: usize) -> &mut [Sch] {
        self.same = self.same.min(i);
        &mut self.l[i..]
    }
    fn truncate(&mut self, n: usize) {
        self.same = self.same.min(n);
        self.l.truncate(n);
    }
    fn remove(&mut self, i: usize) -> Sch {
        self.same = self.same.min(i);
        self.l.remove(i)
    }
    /// Keeps of those from `m` on what `f` says.
    fn retain(&mut self, m: usize, f: impl Fn(usize, &Sch) -> bool) {
        let Some(k) = (m..self.l.len()).find(|&i| !f(i, &self.l[i])) else {
            return;
        };
        let mut n = k;
        for i in k + 1..self.l.len() {
            if f(i, &self.l[i]) {
                self.l[n] = self.l[i];
                n += 1;
            }
        }
        self.truncate(k.max(n));
        self.same = self.same.min(k);
    }
    /// `l` instead; returns what was there.
    fn put(&mut self, l: Vec<Sch>) -> Vec<Sch> {
        self.same = self.l.iter().zip(&l).take(self.same).take_while(|(a, b)| a == b).count();
        std::mem::replace(&mut self.l, l)
    }
}
/// The nodes of what is due, the lowest first, each with its number; it goes on with the one before it. Behind the
/// first `n` are those of the time before, as long as they are on top of these: a way out takes all away, and what
/// comes after it has them again.
#[derive(Default)]
struct Chain {
    l: Vec<(Node, u32)>,
    n: usize,
}
impl Chain {
    fn top(&self) -> u32 {
        if self.n == 0 {
            NONE
        } else {
            self.l[self.n - 1].1
        }
    }
    /// The first `base` stay, `ns` are those above. The number of the highest.
    fn set(&mut self, nodes: &mut Vec<Node>, base: usize, ns: &[Node]) -> u32 {
        let same = self.l[base..]
            .iter()
            .zip(ns)
            .take_while(|(a, b)| Node { up: 0, ..a.0 } == **b)
            .count();
        if same < ns.len() {
            self.l.truncate(base + same);
        }
        for n in &ns[same..] {
            let up = self.l.last().map_or(NONE, |x| x.1);
            nodes.push(Node { up, ..*n });
            self.l.push((*n, nodes.len() as u32 - 1));
        }
        self.n = base + ns.len();
        self.top()
    }
}
/// A binding by value of a pattern not known to match yet: moves path `src` to `p`. `sel`: only if each of these locals
/// has the value given, innermost first.
#[derive(Clone)]
struct Pend {
    src: u32,
    p: Ref,
    ty: Ty,
    sel: Vec<(u32, u32)>,
    done: bool,
}
/// `cur`: how far the brackets with its operands have been read; 0: not looked for yet; `NONE`: there are none.
#[derive(Clone, Copy, Default)]
pub struct Term {
    pub st: u32,
    pub end: u32,
    cur: u32,
    close: u32,
    /// Before a method: what is before it is an operand.
    dot: u32,
}
#[derive(Default)]
pub struct Drops {
    /// Is a pattern binding what it finds?
    pub binds: bool,
    /// Edition 2024: what the condition of an `if let` leaves is dropped before `else`, what the tail of a block leaves
    /// before its variables.
    pub y24: bool,
    sch: Stack,
    /// Places that are not a whole local: (address, offset, type, path). Of the statement being read and those around
    /// it.
    recs: Vec<(Ref, u32, Ty, u32)>,
    /// `recs` by address and offset.
    rec_at: Buckets,
    /// Pointers of boxes that this body owns: what they lead to can be moved.
    pub boxes: Vec<Ref>,
    /// Pointers read from a place that `Deref` or `Index` gave, to go on to what they lead to: see `Fx::own`.
    pub through: Vec<Ref>,
    /// Of the last box that was opened and holds something without a size: where it is, its type, and the pointer. See
    /// `push_unsized`.
    pub held: ((Ref, u32), Ty, Ref),
    /// The place that the last index has made: a move out of it comes right behind.
    pub el: (Ref, u32, Ty),
    kids: Vec<(u32, u32)>, // per path: its first part and the next part of its parent
    // of paths with many parts: these by their fields
    wide: std::collections::HashMap<u32, std::collections::HashMap<u32, u32>>,
    at: Vec<(Ref, u32)>, // per path: a place it was seen at
    /// The paths whose place `at` was set to one that an instruction makes.
    placed: Vec<u32>,
    /// Of `boxes`, `through` and `placed`, for `trim_paths`.
    settled: Settled<3>,
    pend: Vec<Pend>,
    moves: u32,
    /// A type was still open when a value of it moved: maybe it is one that is only copied.
    open: bool,
    /// Set just before an expression is read: its value, or that of the place it borrows (`under`), goes to the
    /// variable of a `let`.
    pub ext: bool,
    pub under: bool,
    pub extm: bool, // the next temporary is of that kind
    pub rel: bool,  // a path with an alias was read
    pub wraps: u32, // the path to read is in parentheses that end before this
    pub unit: u32,  // a `None` in a constant ended here: no cell is in it, whatever its type says
    sup: bool,      // the next `let` is a `super let`
    pub lim: u32,
    /// `Sch::tail` of what becomes due now, or `LABT`.
    pub tail: u32,
    /// The nodes of what was due last, the lowest first; what else is due in the next call, on top.
    /// `low`: what a pattern has bound goes below what is due from this height on.
    chain: Chain,
    low: usize,
    /// The variable of a `let`, whose temporaries are being dropped.
    newest: Option<Node>,
    /// For `note_due`.
    bufs: (Vec<(u32, u32)>, Vec<Node>),
    pub more: Vec<Node>,
    /// `sch` when `chain` was made; how many of `chain` and `keep` there are up to each of its entries, if they are in
    /// that order; was nothing else due then? The last instruction that `note_due` saw; has a path changed since?
    seen: Vec<Sch>,
    tops: Vec<(u32, u32)>,
    /// The locals that say where what is in `chain` is: a panic reads them.
    keep: Vec<u32>,
    plain: bool,
    noted: u32,
    moved: bool,
    /// The expression being read whose temporaries go when it ends (rustc: a terminating scope): where it begins and
    /// what ends it, or 0; see `sibling`.
    pub term: Term,
    /// `Sch::out` and `Sch::tail` for `LABT`.
    pub out: (u32, u32),
    labs: u32,
    /// The last test for a variant: label to go to if it fails, path, variant.
    test: (u32, u32, u32),
    /// How high the stack was after the last condition, without what its pattern binds.
    pub scr: usize,
    /// How high it was after the expression of the last `let` in a condition.
    pub temps: usize,
    /// The type of what the last `let` in a condition looked at, if that was a value and no place.
    pub scrutinee: Ty,
    /// Before a pattern is read: nothing after its last alternative can fail.
    pub top: bool,
    pub(super) roots: Vec<(u32, u32)>, // in a closure: variables of enclosing bodies and their paths
    /// How to get from the variable to the path of each captured value.
    pub chains: Vec<Vec<(u32, Ty)>>,
}
impl Drops {
    /// The types of the temporaries that the last `let` in a condition left on top of the first `due` values.
    pub(super) fn temporaries(&self, due: usize) -> impl Iterator<Item = Ty> + '_ {
        self.sch
            .iter()
            .take(self.temps)
            .skip(due)
            .map(|s| s.ty)
            .filter(|t| *t != Ty::NONE)
    }
    /// The values that are due, and their places if it is not certain that they are used.
    pub fn owed(&self) -> impl Iterator<Item = (Ty, V)> + '_ {
        self.sch
            .iter()
            .filter(|s| s.ty != Ty::NONE)
            .map(|s| (s.ty, if s.own == Own::Part { Unit } else { L(s.p, s.off) }))
    }
}
/// `Drops::tail` in the last expression of a labelled block before edition 2024.
pub const LABT: u32 = 1 << 30;
const LIVE_IN: u32 = 1; // `Path::fld` of a root: there from the start
const COND: u32 = 2; // may never come to be
/// `Path::fld` of what is in a box, whose path is the parent.
pub const CONTENT: u32 = NONE - 1;

impl Fx<'_> {
    #[inline]
    pub(super) fn due(&self) -> usize {
        self.d.sch.len()
    }
    /// The same where the token at `q` was written: a macro may be of a crate of another edition.
    #[inline]
    pub(super) fn y24(&self, q: u32) -> bool {
        if q < crate::load::X0 {
            self.d.y24
        } else {
            self.g.edition_of(q) >= "2024"
        }
    }
    #[inline(never)]
    pub(super) fn reset_drops(&mut self) {
        let y24 = self.dr && self.g.since2024();
        let d = &mut self.d;
        d.y24 = y24;
        d.sch.truncate(0);
        d.seen.clear();
        d.tops.clear();
        d.el.0 = NOREF;
        d.recs.clear();
        d.rec_at.truncate(0);
        d.boxes.clear();
        d.through.clear();
        d.held.2 = NOREF;
        d.kids.clear();
        d.wide.clear();
        d.at.clear();
        d.placed.clear();
        d.settled.clear();
        d.pend.clear();
        d.roots.clear();
        d.chains.clear();
        d.chain.l.clear();
        d.chain.n = 0;
        d.more.clear();
        (d.plain, d.noted, d.moved) = (false, 0, true);
        d.low = usize::MAX;
        d.newest = None;
        d.moves = 0;
        d.open = false;
        (d.ext, d.under, d.extm, d.top) = (false, false, false, false);
        d.wraps = 0;
        d.tail = u32::MAX;
        d.test = (0, 0, 0);
    }
    /// This body may have values that need drop, though others of this crate have none, see `G::mayd`.
    pub fn drops_on(&mut self) {
        if !self.bdr {
            (self.dr, self.bdr, self.unw) = (true, true, self.g.unwinds);
            self.reset_drops();
        }
    }
    /// May a value of this type need drop?
    #[inline]
    pub(crate) fn nd(&self, t: Ty) -> bool {
        mods(t) == 0 && !t.is_prim() && self.bdr && self.nd1(t)
    }
    /// The closure that future `t` may have to keep, see `G::room`.
    #[cold]
    fn lender(&self, t: Ty, closure: CloId) -> Ty {
        let Some(Tk::Closure(_, a)) = self.g.itself(t) else {
            unreachable!()
        };
        self.g.intern(Tk::Closure(closure, a))
    }
    fn nd1(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 || t.is_prim() {
            return false;
        }
        if !t.is_local() && !self.g.hasc(t) {
            return match self.g.nd(t) {
                Answer::No => false,
                Answer::Maybe => {
                    !self.env.iter().any(|b| b.tr == COPY) || self.builtin(COPY, t) != Answer::Yes && self.nd_open(t)
                }
                _ => true,
            };
        }
        let any = |l: Elems| self.telems(l).any(|x| self.nd(x));
        match self.lk(t) {
            Lt::Var => true,
            Lt::Opq(..) => self.builtin(COPY, t) != Answer::Yes,
            Lt::Array(e, n) => !n.is_zero() && self.nd(e),
            Lt::Tuple(s) => any(s),
            Lt::App(d, s) => {
                let t = self.intern_app(d, Few::new().fill((0..s.len()).map(Ty::param)));
                match self.g.nd(t) {
                    Answer::No => false,
                    Answer::Maybe => any(s) || self.g.nd_items(t, &mut vec![]),
                    _ => true,
                }
            }
            Lt::Link(_) if !t.is_local() && matches!(self.g.itself(t), Some(Tk::Closure(..))) => {
                if self.pclos.is_empty() {
                    self.g.needs_drop(t)
                } else {
                    let c = self.clo_of(t);
                    c.caps.iter().any(|c| self.nd(*c))
                        || matches!(c.lends, super::clo::Lends::Keeps(closure) if self.nd(self.lender(t, closure)))
                }
            }
            _ => false,
        }
    }

    /// Does a type that is not `Copy`, and needs drop only if a parameter does, have a part of which the bounds here do
    /// not say that it is `Copy`?
    fn nd_open(&self, t: Ty) -> bool {
        match self.g.tys[t] {
            Tk::Array(e, _) => self.nd(e),
            Tk::Tuple(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                self.g.drop_fields(t).iter().any(|x| self.nd(x.2))
            }
            _ => true,
        }
    }

    // ------------------------------------------------------------ paths
    fn new_path(&mut self, par: u32, fld: u32, ty: Ty, at: (Ref, u32)) -> u32 {
        let q = self.b.paths.len() as u32;
        self.b.paths.push(Path { par, fld, ty });
        self.room.d.kids.push((
            NONE,
            if par == NONE {
                NONE
            } else {
                self.room.d.kids[par as usize].0
            },
        ));
        if par != NONE {
            self.d.kids[par as usize].0 = q;
        }
        self.d.at.push((NOREF, 0));
        self.seen_at(q, at);
        q
    }
    /// The path `q` is at this place, if none is known.
    #[inline]
    fn seen_at(&mut self, q: u32, at: (Ref, u32)) {
        let known = &mut self.d.at[q as usize];
        if known.0 == NOREF {
            *known = at;
            if rk(at.0) == TMP {
                self.d.placed.push(q);
            }
        }
    }
    fn child(&mut self, par: u32, fld: u32, ty: Ty, at: (Ref, u32)) -> u32 {
        let (mut q, mut n) = (self.d.kids[par as usize].0, 0);
        while q != NONE {
            if n == 16 {
                return self.child_wide(par, fld, ty, at);
            }
            n += 1;
            if self.b.paths[q as usize].fld == fld {
                self.seen_at(q, at);
                return q;
            }
            q = self.d.kids[q as usize].1;
        }
        self.new_path(par, fld, ty, at)
    }
    #[cold]
    fn child_wide(&mut self, par: u32, fld: u32, ty: Ty, at: (Ref, u32)) -> u32 {
        let (kids, paths) = (&self.room.d.kids, &self.room.b.paths);
        let l = self.room.d.wide.entry(par).or_insert_with(|| {
            std::iter::successors(Some(kids[par as usize].0), |q| Some(kids[*q as usize].1).filter(|q| *q != NONE))
                .map(|q| (paths[q as usize].fld, q))
                .collect()
        });
        if let Some(&q) = l.get(&fld) {
            self.seen_at(q, at);
            return q;
        }
        l.insert(fld, paths.len() as u32);
        self.new_path(par, fld, ty, at)
    }
    /// Makes the value in local `p` (its address, or a pointer to it) one whose moves are tracked.
    fn root(&mut self, p: Ref, ty: Ty, fld: u32) -> u32 {
        let q = self.new_path(NONE, fld, ty, (p, 0));
        let l = ri(p);
        if self.b.lroot.len() <= l {
            self.b.lroot.resize(l + 1, 0);
        }
        self.b.lroot[l] = q + 1;
        q
    }
    /// The path of a place, if its moves are tracked.
    fn path_of(&self, p: Ref, off: u32, ty: Ty) -> u32 {
        let is_it = |i: usize| {
            let r = &self.d.recs[i];
            (r.0, r.1) == (p, off) && self.same(r.2, ty) != Answer::No
        };
        if let Some(i) = self.d.rec_at.find((p, off), is_it) {
            return self.d.recs[i].3;
        }
        if off == 0 && matches!(rk(p), ADDR | LOC) {
            if let Some(&q) = self.b.lroot.get(ri(p)) {
                if q != 0 && self.same(self.b.paths[q as usize - 1].ty, ty) != Answer::No {
                    return q - 1;
                }
            }
        }
        NONE
    }
    #[inline]
    pub(super) fn path_at(&self, e: E) -> u32 {
        if self.b.paths.is_empty() {
            NONE
        } else {
            self.path_at1(e)
        }
    }
    fn path_at1(&self, e: E) -> u32 {
        match e.v() {
            L(p, o) => self.path_of(p, o, e.ty()),
            Var(l) => self.path_of(mk(ADDR, l), 0, e.ty()),
            _ => NONE,
        }
    }
    /// `n` is the place of field `fld`, of type `fty`, of the value of type `ty` at `o`.
    #[inline]
    pub(super) fn note_field(&mut self, o: (Ref, u32), ty: Ty, fld: u32, fty: Ty, n: (Ref, u32)) {
        if !self.b.paths.is_empty() {
            self.note_field1(o, ty, fld, fty, n);
        }
    }
    #[inline(never)]
    fn note_field1(&mut self, o: (Ref, u32), ty: Ty, fld: u32, fty: Ty, n: (Ref, u32)) {
        let q = self.path_of(o.0, o.1, ty);
        if q == NONE || !self.incl && !self.nd(fty) {
            return;
        }
        let q = self.child(q, fld, fty, n);
        self.push_rec(n.0, n.1, fty, q);
    }
    fn push_rec(&mut self, p: Ref, off: u32, ty: Ty, path: u32) {
        self.d.recs.push((p, off, ty, path));
        self.d.rec_at.push((p, off));
    }
    /// The same place, by another access.
    pub(super) fn note_same(&mut self, a: E, b: E) {
        let q = self.path_at(a);
        if let L(p, o) = b.v() {
            if q != NONE {
                self.push_rec(p, o, b.ty(), q);
            }
        }
    }
    #[inline]
    pub(super) fn recs(&self) -> usize {
        self.d.recs.len()
    }
    #[inline]
    pub(super) fn trim_recs(&mut self, n: usize) {
        self.d.recs.truncate(n);
        self.d.rec_at.truncate(n);
    }
    /// Instructions from `n` on are gone.
    pub(super) fn trim_paths(&mut self, n: u32) {
        let Drops { boxes, through, at, placed, settled, .. } = &mut self.d;
        let [first_box, first_through, first_placed] = settled.before(n);
        retain_from(boxes, first_box, |q| rk(*q) != TMP || (ri(*q) as u32) < n);
        retain_from(through, first_through, |q| (ri(*q) as u32) < n);
        retain_from(placed, first_placed, |q| {
            let place = &mut at[*q as usize].0;
            let stays = rk(*place) == TMP && (ri(*place) as u32) < n;
            if !stays && rk(*place) == TMP {
                *place = NOREF;
            }
            stays
        });
        settled.set(n, [boxes.len(), through.len(), placed.len()]);
    }
    fn ev(&mut self, o: u8, a: u32, b: u32) {
        if !self.dead || self.ghost {
            self.raw(o, 0, t::UNIT, a, b);
            self.d.moved = true;
            if o == op::MOVEP {
                self.d.moves += 1;
            }
        }
    }
    /// The value at this place is used up by whoever reads it now.
    #[inline]
    pub(super) fn moved(&mut self, p: Ref, off: u32, ty: Ty) {
        if !self.b.paths.is_empty() || matches!(rk(p), OBJ | TMP) && !ty.base().is_prim() {
            self.moved1(p, off, ty);
        }
    }
    #[inline(never)]
    fn moved1(&mut self, p: Ref, off: u32, ty: Ty) {
        if self.dead && !self.ghost || !self.nd(ty) {
            return;
        }
        let q = self.path_of(p, off, ty);
        if q == NONE {
            return self.unowned(p, off, ty);
        }
        let copy = self.builtin(COPY, ty);
        self.d.open |= copy == Answer::Maybe;
        if copy != Answer::Yes {
            self.movable(q);
            let tk = self.p.saturating_sub(1);
            self.ev(op::MOVEP, q, tk);
        }
    }
    /// Rejects a move out of what keeps its value: a static, and what is behind a pointer or an index. It needs no
    /// flow.
    #[inline]
    pub(super) fn unowned(&self, p: Ref, off: u32, ty: Ty) {
        if (rk(p) != ADDR || p == self.d.el.0)
            && !(!ty.is_local() && self.g.nature(ty).has_all(Nature::ASKED.and(Nature::IS_COPY)))
        {
            self.unowned1(p, off, ty);
        }
    }
    #[inline(never)]
    fn unowned1(&self, mut p: Ref, off: u32, ty: Ty) {
        // Behind a pointer; an element.
        let x = self.d.el;
        let (mut ptr, mut elem) = (
            false,
            x.0 == p
                && (x.1 == off && self.same(x.2, ty) != Answer::No
                    || off >= x.1 && self.conc(ty) && self.conc(x.2) && {
                        let (a, b) = (self.g.layout(ty).size as u32, self.g.layout(x.2).size as u32);
                        a < b && off < x.1 + b
                    }),
        );
        while rk(p) == TMP {
            if self.d.boxes.contains(&p) {
                break;
            }
            let i = &self.b.insts[ri(p)];
            match i.op {
                op::ELEM | op::FIELD | op::PADD => {}
                op::LOAD | op::CALL | op::CALLG => {
                    ptr = i.ty != Ty::NONE && mods(i.ty) != 0;
                    break;
                }
                _ => break,
            }
            p = i.a;
            elem |= x.0 == p;
        }
        // A pointer of two words is two numbers.
        if rk(p) == LOC && !self.d.boxes.contains(&p) {
            let l = &self.b.locals[ri(p)];
            ptr = l.ty != Ty::NONE && mods(l.ty) != 0 || l.ty == t::USIZE && l.flags & OWNED == 0;
        }
        let fixed = rk(p) == OBJ && !self.g.ob(ri(p)).cst;
        if !(ptr | elem | fixed) || self.builtin(COPY, ty) != Answer::No || self.sh(ty) == t::NEVER {
            return;
        }
        let t = self.tn(ty);
        if elem {
            return self.tell_later(self.moves_at(), format!("cannot move out of type `[{t}]`, a non-copy slice"));
        }
        if ptr {
            return self
                .tell_later(self.moves_at(), format!("cannot move out of a value of type `{t}` behind a pointer"));
        }
        let o = ri(p) as u32;
        if let Some(c) = self
            .g
            .all(&self.g.consts)
            .map(|i| &self.g.consts[i])
            .find(|c| c.kind.is_static() && c.obj.peek() == o)
        {
            self.tell_later(self.p, format!("cannot move out of static item `{}`", self.g.name(c.name)));
        }
    }
    /// Tells of a wrong move once the body is read, if the borrow checker does not: that knows the names of places.
    #[cold]
    fn tell_later(&self, tok: u32, msg: String) {
        let e = CompileError::new(tok, msg);
        if !self.tl_on {
            e.raise();
        }
        self.wrong_move.borrow_mut().get_or_insert(Box::new(e));
    }
    /// Has it a `drop` of its own that needs all of it? That of a box does not touch what is in it.
    fn solid(&self, t: Ty) -> bool {
        self.adt_of(t)
            .is_some_and(|d| self.g.adts[d].drop.is_some() && !self.g.is_lang(d, La::BOX))
    }
    fn movable(&self, q: u32) {
        let mut a = self.b.paths[q as usize].par;
        while a != NONE {
            let x = self.b.paths[a as usize];
            if self.solid(self.sh(x.ty)) {
                self.tell_later(
                    self.moves_at(),
                    format!("cannot move out of type `{}`, which implements the `Drop` trait", self.tn(x.ty)),
                );
                return;
            }
            a = x.par;
        }
    }
    /// The pattern has tested the place for a variant; label `fl` is where to go if it is another one.
    #[inline]
    pub(super) fn is_variant(&mut self, p: Ref, off: u32, ty: Ty, v: u32, fl: u32) {
        if !self.b.paths.is_empty() {
            self.is_variant1(p, off, ty, v, fl);
        }
    }
    #[inline(never)]
    fn is_variant1(&mut self, p: Ref, off: u32, ty: Ty, v: u32, fl: u32) {
        let q = self.path_of(p, off, ty);
        if q == NONE {
            return;
        }
        self.ev(op::VARP, q, v);
        self.d.test = (
            if fl != 0 && self.b.labels[fl as usize].refs == 1 {
                fl
            } else {
                0
            },
            q,
            v,
        );
    }
    /// At label `fl`, where the pattern has failed: if one test only leads here, it is known which.
    pub(super) fn not_variant(&mut self, fl: u32) {
        let (l, q, v) = self.d.test;
        if self.dr && l == fl && l != 0 && self.b.labels[fl as usize].refs == 1 {
            self.ev(op::VARP, q, v | 1 << 31);
        }
    }

    // ------------------------------------------------------------ what is due
    /// Behind each instruction, in a body that may own something: if a panic may come out of it, notes what is to be
    /// dropped then.
    #[inline]
    pub(super) fn may_unwind(&mut self, o: u8) {
        if (o <= op::SHR
            || o >= op::CHKIDX && o <= op::CHKNE
            || matches!(o, op::CALL | op::CALLG | op::DROP | op::NEG | op::TRAP))
            && self.unw
            && !self.dead
            && !self.cmode
            && !(self.b.due.is_empty()
                && self.d.sch.is_empty()
                && self.d.pend.is_empty()
                && self.d.newest.is_none()
                && self.d.more.is_empty())
        {
            self.note_due(o == op::DROP);
        }
    }
    /// The same order as `exit_to(0)`.
    #[inline(never)]
    fn note_due(&mut self, drop: bool) {
        let i = self.pos() - 1;
        let plain =
            self.d.pend.is_empty() && self.d.newest.is_none() && self.d.more.is_empty() && self.d.low == usize::MAX;
        let (last, moved) =
            (std::mem::replace(&mut self.d.noted, i), std::mem::replace(&mut self.d.moved, drop) || drop);
        let same = self.d.sch.same.min(self.d.seen.len());
        let equal = self.d.seen[same..] == self.d.sch[same..];
        if plain && self.d.plain && equal {
            // The same, and it is not another way that leads here: what `last` has found counts on.
            for k in 0..self.d.keep.len() {
                let l = self.d.keep[k];
                self.stays(l);
            }
            if moved || self.block_start > last {
                let top = self.d.chain.top();
                self.due_at(i, top);
            }
            return;
        }
        self.d.plain = plain;
        if !equal {
            self.d.seen.truncate(same);
            self.room.d.seen.extend_from_slice(&self.room.d.sch[same..]);
        }
        let n = self.due();
        self.d.sch.same = n;
        // The first `c` have their nodes.
        let c = if equal { n } else { same }.min(self.d.tops.len());
        let (mut l, mut ns) = std::mem::take(&mut self.d.bufs);
        l.truncate(c);
        ns.clear();
        l.extend((c as u32..n as u32).map(|i| {
            let x = &self.d.sch[i as usize];
            (
                if x.lim != u32::MAX {
                    2 * x.lim
                } else if x.tail != u32::MAX {
                    2 * x.tail + 1
                } else {
                    2 * i + 2
                },
                i,
            )
        }));
        let mut tops = std::mem::take(&mut self.d.tops);
        let node = |s: Sch| {
            (s.own == Own::Env || self.nd(s.ty)).then_some(Node {
                ty: s.ty,
                p: s.p,
                off: s.off,
                x: 0,
                b: s.path,
                up: 0,
            })
        };
        let sorted = l[c.saturating_sub(1)..].windows(2).all(|w| w[0].0 <= w[1].0);
        let (mut base, mut kept) = (0, 0);
        // Temporaries that live as long as the variables are below them.
        let k = if sorted && self.d.low == usize::MAX {
            tops.truncate(c);
            if let Some(t) = tops.last() {
                (base, kept) = (t.0 as usize, t.1 as usize);
            }
            for x in &l[c..] {
                ns.extend(node(self.d.sch[x.1 as usize]));
                tops.push(((base + ns.len()) as u32, 0));
            }
            n
        } else {
            tops.clear();
            if !sorted {
                l.sort_unstable();
            }
            let k = l
                .iter()
                .position(|x| x.1 as usize >= self.d.low && self.d.sch[x.1 as usize].lim != self.d.low as u32)
                .unwrap_or(n);
            ns.extend(l[..k].iter().filter_map(|x| node(self.d.sch[x.1 as usize])));
            k
        };
        // Bound by a pattern, but not variables yet.
        for (i, x) in self.d.pend.iter().enumerate() {
            if x.done && !self.d.pend[..i].iter().any(|y| y.p == x.p) && self.nd(x.ty) {
                ns.push(Node {
                    ty: x.ty,
                    p: x.p,
                    off: 0,
                    x: 0,
                    b: self.b.lroot.get(ri(x.p)).map_or(NONE, |q| q.wrapping_sub(1)),
                    up: 0,
                });
            }
        }
        ns.extend(self.d.newest);
        ns.extend(l[k..].iter().filter_map(|x| node(self.d.sch[x.1 as usize])));
        ns.extend_from_slice(&self.d.more);
        let mut keep = std::mem::take(&mut self.d.keep);
        keep.truncate(kept);
        for l in &keep {
            self.stays(*l);
        }
        let mut t = c.min(tops.len());
        for (i, x) in ns.iter().enumerate() {
            while t < tops.len() && tops[t].0 as usize <= base + i {
                tops[t].1 = keep.len() as u32;
                t += 1;
            }
            keep.extend(self.findable(x.p));
        }
        for t in &mut tops[t..] {
            t.1 = keep.len() as u32;
        }
        (self.d.keep, self.d.tops) = (keep, tops);
        let top = self.room.d.chain.set(&mut self.room.b.nodes, base, &ns);
        self.due_at(i, top);
        self.d.bufs = (l, ns);
    }
    /// Instructions are gone.
    #[inline]
    pub(super) fn again_due(&mut self) {
        self.d.plain = false;
        self.d.tops.clear();
    }
    fn due_at(&mut self, i: u32, top: u32) {
        if top != NONE
            || self.b.due.last().is_some_and(|d| d.1 != NONE)
            || !self.b.paths.is_empty() && !self.b.due.is_empty()
        {
            self.b.due.push((i, top));
        }
    }
    /// Takes entry `i` out before its drop, if somebody asks for what is due then. Puts nothing back: see `restore`. In
    /// the middle something stays for it, so that the others keep their places.
    fn popped(&mut self, i: usize) {
        if self.g.lines {
            self.drop_line(i);
        }
        if !self.unw {
            return;
        }
        if i + 1 == self.due() {
            self.d.sch.truncate(i);
        } else {
            let s = self.d.sch.at(i);
            (s.own, s.ty) = (Own::Value, t::UNIT);
        }
    }
    /// Emits the drop of the value at `p + off`. It counts as a call.
    pub(super) fn drop_at(&mut self, ty: Ty, p: Ref, off: u32, path: u32, x: u16) {
        if self.dead && !self.ghost {
            return;
        }
        // `states` and `const_drops` want to see a place as it is, also if `safe`: it is read at once.
        let a = if off == 0 { p } else { self.addr(p, off) };
        self.b.ncalls += 1;
        self.b.ndrops += 1;
        self.u(a);
        // What is wrong with it is told at the name.
        let tk = if self.cmode { self.named_at(a, NONE) } else { NONE };
        if tk != NONE {
            let m = (self.pos(), tk);
            self.marks.push(m);
        }
        let r = self.raw(op::DROP, x, ty, a, path);
        if tk != NONE {
            let m = (self.pos(), self.p);
            self.marks.push(m);
        }
        self.last_call = r;
        self.last_side = self.pos();
    }
    /// The same at once, for all of it.
    pub(super) fn drop_now(&mut self, ty: Ty, p: Ref) {
        self.drop_at(ty, p, 0, NONE, 0);
    }
    fn drop_due(&mut self, s: Sch) {
        if self.dead && !self.ghost || s.own != Own::Env && !self.nd(s.ty) {
            return;
        }
        self.drop_at(s.ty, s.p, s.off, s.path, 0);
        if s.own == Own::Env && !self.coro.own.is_empty() {
            self.lent_call(FEND);
        }
        if s.cond {
            self.ev(op::MOVEP, s.path, NONE);
        }
    }
    /// The end of a scope: drops what became due since the stack was `m` high.
    #[inline]
    pub(super) fn leave(&mut self, m: usize) {
        if self.due() > m {
            self.leave_to(m, self.due());
        }
    }
    /// The same, except for what is above `n`.
    #[inline(never)]
    pub(super) fn leave_to(&mut self, m: usize, n: usize) {
        for i in (m..n).rev() {
            let s = self.d.sch[i];
            if s.lim > m as u32 {
                self.popped(i);
                self.drop_due(s);
                if self.coro.out != Ty::NONE {
                    self.out_of_scope(L(s.p, 0));
                }
            }
        }
        self.d.sch.retain(m, |i, s| i >= n || s.lim <= m as u32);
    }
    /// Those due since `n` go below those from `m` to `n`.
    pub(super) fn under(&mut self, m: usize, n: usize) {
        self.d.sch.from(m).rotate_left(n - m);
    }
    /// The values due between these heights are dropped here, on one way of several.
    pub(super) fn drop_run(&mut self, m: usize, n: usize) {
        let old = self.unw.then(|| self.d.sch.to_vec());
        for i in (m..n).rev() {
            let s = self.d.sch[i];
            self.popped(i);
            self.drop_due(s);
        }
        if let Some(l) = old {
            self.d.sch.put(l);
        }
    }
    /// Is nothing due but what is on the stack?
    pub(super) fn quiet_due(&self) -> bool {
        self.d.pend.is_empty() && self.d.newest.is_none() && self.d.more.is_empty() && self.d.low == usize::MAX
    }
    /// All that is due, the last one to be dropped first.
    pub(super) fn in_order(&self) -> Vec<Sch> {
        let mut l: Vec<(u32, usize)> = self.d.sch.iter().enumerate().map(|(i, s)| (s.rank(i), i)).collect();
        if !l.is_sorted() {
            l.sort_unstable();
        }
        l.into_iter().map(|(_, i)| self.d.sch[i]).collect()
    }
    /// One drop of the common chain.
    pub(super) fn drop_far(&mut self, s: Sch) {
        self.drop_due(s);
        if let Some(l) = self.findable(s.p) {
            self.stays(l);
        }
    }
    /// A jump out of all scopes since the stack was `m` high.
    #[inline]
    pub(super) fn exit_to(&mut self, m: usize) {
        if self.due() > m {
            self.exit_far(m, 0);
        }
    }
    /// A `break` to entry `i` of `cx`, whose scope began at height `m`.
    #[inline]
    pub(super) fn exit_cx(&mut self, m: usize, i: usize) {
        if self.due() > m {
            self.exit_far(m, i as u32 + 1);
        }
    }
    /// The labelled block that is entry `i` of `cx` is over: its temporaries belong to the statement around it.
    pub(super) fn outlive(&mut self, i: usize) {
        for k in 0..self.due() {
            if self.d.sch[k].out == i as u32 + 1 {
                self.d.sch.at(k).out = 0;
            }
        }
    }
    #[inline(never)]
    fn exit_far(&mut self, m: usize, to: u32) {
        if self.dead && !self.ghost {
            return;
        }
        let mut l: Vec<(u32, usize)> = (m..self.due())
            .filter(|&i| {
                let s = &self.d.sch[i];
                s.lim > m as u32 && s.out.wrapping_sub(1) >= to
            })
            .map(|i| (self.d.sch[i].rank(i), i))
            .collect();
        l.sort_unstable();
        let old = self.unw.then(|| self.d.sch.to_vec());
        // Another one may go on at any drop of the second or a later one, see `tails.rs`.
        let (start, room) = (self.pos(), !self.dead && !self.b.outs.is_empty());
        for (_, i) in l.into_iter().rev() {
            let s = self.d.sch[i];
            self.popped(i);
            if room {
                self.raw(op::NOP, 0, t::UNIT, 0, 0);
            }
            self.drop_due(s);
        }
        if !self.dead && self.pos() > start {
            let end = self.pos();
            self.b.outs.push(Out { start, end });
        }
        if let Some(l) = old {
            self.d.sch.put(l);
        }
    }
    /// Forgets what is due since then: all ways on have dropped it.
    #[inline]
    pub(super) fn forget(&mut self, m: usize) {
        if self.due() > m {
            self.d.sch.retain(m, |_, s| s.lim <= m as u32);
        }
    }
    /// A variable or parameter at `v`; without a value yet unless `init`.
    #[inline]
    pub(super) fn declare(&mut self, ty: Ty, v: V, init: bool) {
        if !ty.is_prim() && mods(ty) == 0 {
            self.declare1(ty, v, init);
        }
    }
    #[inline(never)]
    fn declare1(&mut self, ty: Ty, v: V, init: bool) {
        let p = match v {
            L(p, 0) => p,
            Var(l) => mk(ADDR, l),
            _ => return,
        };
        if !self.nd(ty) {
            return;
        }
        // An argument of an `async fn` is owned by the future, up to here.
        let held = if self.coro.out != Ty::NONE && rk(p) == TMP {
            self.path_of(p, 0, ty)
        } else {
            NONE
        };
        let path = if held != NONE { held } else { self.root(p, ty, 0) };
        if held != NONE {
            self.d.moves += 1;
        } else if init {
            self.ev(op::INITP, path, 0);
        } else {
            self.ev(op::MOVEP, path, NONE);
        }
        self.d.sch.push(Sch {
            ty,
            p,
            off: 0,
            path,
            lim: u32::MAX,
            tail: u32::MAX,
            own: Own::Value,
            cond: false,
            out: 0,
        });
    }
    /// A value in flight at `p + off`, until `land` or `take_arg`.
    #[inline]
    pub(super) fn part(&mut self, ty: Ty, p: Ref, off: u32) {
        if !ty.is_prim() && mods(ty) == 0 {
            self.part1(ty, p, off);
        }
    }
    /// An expression begins here whose temporaries go when it ends. Gives what is to be put back then.
    #[inline]
    pub(super) fn term(&mut self, end: u32) -> Term {
        std::mem::replace(&mut self.room.d.term, Term { st: self.room.p, end, cur: 0, close: 0, dot: 0 })
    }
    /// An operand is there. Those of `Drops::term` itself, not of what is in it, live in the same scope as its
    /// temporaries: what comes last is dropped first. That is a call, or what is made of fields or elements; for
    /// operators see `left`.
    #[cold]
    #[inline(never)]
    fn sibling(&mut self) {
        let (g, p) = (self.g, self.p);
        let mut x = self.d.term;
        if x.cur == 0 {
            // `(e)` is `e`. Then a path or a value with fields and calls behind it; the last brackets count.
            (x.cur, x.close) = (NONE, NONE);
            let mut q = x.st;
            let ends = |q: u32| {
                q >= x.end
                    || matches!(
                        g.tok(q).kind(),
                        k::SEMI | k::RC | k::LC | k::RP | k::RB | k::COMMA | k::FATARROW | k::ANDAND | k::OROR
                    )
            };
            let single = |q: u32| {
                let e = q + g.tok(q).payload();
                let mut i = q + 1;
                while i <= e && g.tok(i).kind() != k::COMMA {
                    i += if opens(g.tok(i)) { g.tok(i).payload() } else { 0 } + 1;
                }
                i > e && e > q + 1
            };
            while g.tok(q).kind() == k::LP && single(q) && ends(q + g.tok(q).payload() + 1) {
                q += 1;
            }
            let mut angles = false;
            while !ends(q)
                || g.tok(q).kind() == k::LC
                    && !self.nostruct
                    && q > x.st
                    && matches!(g.tok(q - 1).kind(), k::IDENT | k::GT | k::SHR)
            {
                let t = g.tok(q);
                if opens(t) {
                    let e = q + t.payload();
                    if ends(e + 1) {
                        (x.cur, x.close) = (q + 1, e);
                        if q > x.st + 1 {
                            x.dot = match g.tok(q - 1).kind() {
                                k::IDENT if g.tok(q - 2) == k::DOT => q - 2,
                                k::GT | k::SHR => (x.st..q).rev().take(64).find(|i| g.tok(*i) == k::DOT).unwrap_or(0),
                                _ => 0,
                            };
                        }
                        break;
                    }
                    angles = false;
                    q = e + 1;
                    continue;
                }
                match t.kind() {
                    k::LT if q > x.st && g.tok(q - 1) == k::PATH => angles = true,
                    k::IDENT | k::PATH | k::DOT | k::INT => {}
                    k::KW if t == kw(s::SELF) || t == kw(s::SELFTY) || t == kw(s::CRATE) || t == kw(s::SUPER) => {}
                    _ if angles || t == odd::QUEST => {}
                    _ => break,
                }
                q += 1;
            }
        }
        if x.cur != NONE && (x.cur..=x.close).contains(&p) {
            while x.cur < p {
                let t = g.tok(x.cur);
                let n = x.cur + if opens(t) { t.payload() } else { 0 } + 1;
                if n > p {
                    break;
                }
                x.cur = n;
            }
            // It is whole, or is what the method is called on; not the left side of an operator.
            if x.cur == p
                && (p == x.close || g.tok(p).kind() == k::COMMA || matches!(g.tok(p - 1).kind(), k::LP | k::LB | k::LC))
            {
                self.d.tail = self.d.sch.len() as u32;
            }
        } else if x.dot != 0 && (x.dot..x.cur).contains(&p) {
            self.d.tail = self.d.sch.len() as u32;
        }
        self.d.term = x;
    }
    /// The left operand of the operator before the cursor is there, which binds as `pr` says; it began at `st`.
    #[cold]
    #[inline(never)]
    pub(super) fn left(&mut self, st: u32, pr: u8) {
        let (g, x) = (self.g, self.d.term);
        // Only brackets may be before it, and nothing behind that binds less.
        if st < x.st || st > x.st + 32 || (x.st..st).any(|q| g.tok(q).kind() != k::LP) {
            return;
        }
        let (mut q, mut operand) = (self.p, false);
        let mut open = st - x.st;
        let ends = |t: u32| matches!(t.kind(), k::SEMI | k::RC | k::RB | k::COMMA | k::FATARROW | k::ANDAND | k::OROR);
        loop {
            let t = g.tok(q);
            // They are those of a tuple, whose elements live in a scope of their own.
            if q < x.end && open != 0 && t.kind() == k::COMMA {
                return;
            }
            if q >= x.end || ends(t) || operand && t.kind() == k::LC && self.nostruct {
                break;
            }
            // Behind such a bracket nothing may follow that takes it as an operand.
            if t.kind() == k::RP {
                open = open.saturating_sub(1);
                q += 1;
                if q >= x.end || ends(g.tok(q)) || matches!(g.tok(q).kind(), k::RP | k::LC) {
                    continue;
                }
                return;
            }
            if operand && t < 64 && t != k::LT && matches!(crate::fx::prec(t), 1..) && crate::fx::prec(t) <= pr {
                return;
            }
            operand = opens(t)
                || matches!(t.kind(), k::IDENT | k::INT | k::FLOAT | k::STR | k::GT | k::KW)
                || t == odd::QUEST;
            q += if opens(t) { t.payload() } else { 0 } + 1;
        }
        self.d.tail = self.d.sch.len() as u32;
    }
    #[inline(never)]
    fn part1(&mut self, ty: Ty, p: Ref, off: u32) {
        if self.nd(ty) || self.coro.out != Ty::NONE {
            self.d.sch.push(Sch {
                ty,
                p,
                off,
                path: NONE,
                lim: u32::MAX,
                tail: u32::MAX,
                own: Own::Part,
                cond: false,
                out: 0,
            });
            if self.d.term.st != 0 {
                self.sibling();
            }
        }
    }
    #[inline]
    pub(super) fn land(&mut self, m: usize) {
        if self.due() > m {
            self.d.sch.retain(m, |_, s| s.own != Own::Part);
        }
    }
    #[inline(never)]
    pub(super) fn take_args(&mut self, base: usize) {
        for i in base..self.args.len() {
            let a = self.args[i].0;
            if let Some(k) = self.d.sch.iter().rposition(|s| s.own == Own::Part && s.p == a && s.off == 0) {
                self.d.sch.remove(k);
            }
        }
    }
    /// A place for an argument that is compiled later than those after it, though evaluated before them.
    pub(super) fn reserve(&mut self, ty: Ty) -> (Ref, u32) {
        let p = self.memlocal(ty).p;
        let q = self.root(p, ty, 0);
        self.ev(op::MOVEP, q, NONE);
        (p, q)
    }
    /// From here on the argument may be there.
    pub(super) fn await_(&mut self, ty: Ty, (p, path): (Ref, u32)) {
        self.d.sch.push(Sch {
            ty,
            p,
            off: 0,
            path,
            lim: u32::MAX,
            tail: u32::MAX,
            own: Own::Part,
            cond: false,
            out: 0,
        });
        if self.d.term.st != 0 {
            self.sibling();
        }
    }
    /// The last argument queued is the one.
    pub(super) fn arrive(&mut self, (p, path): (Ref, u32)) {
        let (a, _) = *self.args.last().unwrap();
        let Some(k) = self.d.sch.iter().rposition(|s| s.own == Own::Part && s.p == a && s.off == 0) else {
            return;
        };
        let ty = self.d.sch.remove(k).ty;
        self.copy(ty, p, 0, a, 0);
        self.ev(op::INITP, path, 0);
        self.args.last_mut().unwrap().0 = p;
    }
    /// Is `p` in memory that a pointer leads to? That may be a box, which the end of a scope frees though its content
    /// has moved.
    #[cold]
    pub(super) fn through(&self, mut p: Ref) -> bool {
        while rk(p) == TMP && matches!(self.b.insts[ri(p)].op, op::FIELD | op::PADD | op::ELEM) {
            p = self.b.insts[ri(p)].a;
        }
        rk(p) == TMP && self.b.insts[ri(p)].op == op::LOAD
    }
    /// Would building a value at `d` overwrite one in flight, which an exit from here on has yet to drop?
    pub(super) fn clash(&self, d: Dst, m: usize) -> bool {
        // Where offsets are not known yet, a part has an address of its own.
        let base = |mut p: Ref| {
            while rk(p) == TMP && matches!(self.b.insts[ri(p)].op, op::FIELD | op::PADD | op::ELEM) {
                p = self.b.insts[ri(p)].a;
            }
            p
        };
        d.p != NOREF
            && self.d.sch[m.min(self.due())..]
                .iter()
                .any(|s| s.own == Own::Part && (s.p == d.p || base(s.p) == base(d.p)))
    }
    /// Makes an rvalue a temporary: a place, whose value is dropped at the end of the statement, or with the variables
    /// of the block. `track`: it may be moved out of.
    #[inline(never)]
    pub(super) fn own_temp(&mut self, e: E, track: bool) -> E {
        let ext = std::mem::take(&mut self.d.extm);
        let p = match e.v() {
            M(p, 0) if rk(p) == ADDR && self.b.lroot.get(ri(p)).is_none_or(|q| *q == 0) => p,
            _ => {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                if let M(q, 0) = e.v() {
                    if !self.cmode && rk(q) == TMP && self.b.insts[ri(q)].op == op::ACADDR {
                        self.b.shared.push((ri(d.p) as u32, q));
                    }
                }
                d.p
            }
        };
        // A `break` may go around what the last expression of a labelled block makes.
        let lab = self.d.tail == LABT;
        let cond = if ext {
            self.b.labels.len() as u32 != self.d.labs
        } else {
            lab
        };
        let path = if track || cond {
            self.root(p, e.ty(), if cond { COND } else { 0 })
        } else {
            NONE
        };
        if path != NONE {
            self.ev(op::INITP, path, 0);
        }
        if cond {
            self.d.moves += 1;
        }
        if self.kctx {
            self.name_temp(p);
        }
        self.room.d.sch.push(Sch {
            ty: e.ty(),
            p,
            off: 0,
            path,
            lim: if ext { self.room.d.lim } else { u32::MAX },
            tail: if lab { self.room.d.out.1 } else { self.room.d.tail },
            own: Own::Value,
            cond,
            out: if lab && !ext { self.room.d.out.0 } else { 0 },
        });
        E::new(e.ty(), L(p, 0))
    }
    /// A value nobody uses.
    #[inline]
    pub(super) fn drop_unused(&mut self, e: E) {
        if self.nd(e.ty()) {
            self.drop_unused1(e);
        } else if let J(..) = e.v() {
            self.rv(e);
        }
    }
    #[inline(never)]
    fn drop_unused1(&mut self, e: E) {
        let e = self.rv(e);
        if let M(..) = e.v() {
            self.own_temp(e, false);
        }
    }
    /// `pl = v` is about to store: drops what is there. `path` is that of the place. If that panics, `v` gets there all
    /// the same.
    #[inline]
    pub(super) fn drop_old(&mut self, pl: E, path: u32, v: E) -> E {
        if self.nd(pl.ty()) {
            self.drop_old1(pl, path, v)
        } else {
            v
        }
    }
    #[inline(never)]
    fn drop_old1(&mut self, pl: E, path: u32, mut v: E) -> E {
        let (p, off) = match pl.v() {
            L(p, o) => (p, o),
            Var(l) => (mk(ADDR, l), 0),
            _ => return v,
        };
        if self.unw && !self.dead && !self.cmode {
            if !matches!(v.v(), M(..) | L(..)) {
                let d = self.memlocal(pl.ty());
                self.put(d, v);
                v = E::new(v.ty(), M(d.p, 0));
            }
            // A panic finds a static only by its address in a register or the frame.
            let at = |s: &mut Self, p: Ref, o: u32| {
                if rk(p) == OBJ {
                    (s.e1(op::PADD, t::UNIT, p, o), 0)
                } else {
                    (p, o)
                }
            };
            if let M(q, o) | L(q, o) = v.v() {
                let ((p, off), (q, o)) = (at(self, p, off), at(self, q, o));
                self.d.more = vec![
                    Node { ty: pl.ty(), p, off, x: N_TO, b: path, up: 0 },
                    Node { ty: pl.ty(), p: q, off: o, x: N_FROM, b: NONE, up: 0 },
                ];
            }
        }
        let x = if self.pk && self.unaligned(pl.ty(), p, off) != NONE {
            DF_PACK
        } else {
            0
        };
        self.drop_at(pl.ty(), p, off, path, x);
        self.d.more.clear();
        v
    }
    pub(super) fn filled(&mut self, path: u32) {
        if path != NONE {
            self.ev(op::INITP, path, 0);
        }
    }

    #[inline]
    pub(super) fn end_stmt(&mut self, m: usize) {
        self.leave(m);
        (self.d.ext, self.d.under, self.d.extm) = (false, false, false);
    }
    /// An operator follows, so what its left operand borrows does not live on after all.
    #[inline(never)]
    pub(super) fn unextend(&mut self, m: usize) {
        let lim = self.d.lim;
        if m as u32 >= lim {
            for s in self.d.sch.from(m) {
                if s.lim == lim {
                    s.lim = u32::MAX;
                }
            }
        }
    }
    /// `return e`, where building the result would overwrite something an exit has to drop first.
    pub(super) fn ret_first(&mut self, e: E) {
        let e = self.temp(e);
        self.exit_to(0);
        let l = self.d.sch.put(vec![]);
        let e = self.pre0::<false>(e);
        self.ret1(e);
        self.d.sch.put(l);
    }

    // ------------------------------------------------------------ let
    /// Begins the initialiser of a `let`; returns what `end_let` needs.
    pub(super) fn begin_let(&mut self) -> (u32, u32) {
        let old = (self.d.lim, self.d.labs | (std::mem::take(&mut self.d.sup) as u32) << 31);
        (self.d.lim, self.d.labs, self.d.ext) = (self.due() as u32, self.b.labels.len() as u32, true);
        old
    }
    /// The end of the `let` before its variables are declared: its temporaries go, those that live on belong to the
    /// block now.
    pub(super) fn end_let(&mut self, m: usize, old: (u32, u32)) {
        if old.1 >> 31 == 0 {
            if self.d.sch[m..].iter().any(|s| s.own == Own::Around) {
                for s in self.d.sch.from(m) {
                    if s.own == Own::Around {
                        (s.own, s.lim) = (Own::Value, u32::MAX);
                    }
                }
            }
            self.d.low = m;
            self.leave(m);
            self.d.low = usize::MAX;
            for s in self.d.sch.from(m) {
                if s.lim == m as u32 {
                    (s.lim, s.tail) = (u32::MAX, u32::MAX);
                }
            }
        } else {
            for s in self.d.sch.from(m) {
                s.lim = if s.lim == m as u32 && s.own != Own::Around {
                    u32::MAX
                } else {
                    AROUND
                };
            }
        }
        (self.d.lim, self.d.labs) = (old.0, old.1 << 1 >> 1);
        (self.d.ext, self.d.under, self.d.extm) = (false, false, false);
    }
    /// `super let`: its variables are named in the block that began at height `m`, but live as long as a temporary of
    /// its last expression would. If that is until the end of the statement around, `lim` is `m` up to the end of the
    /// block. So it always is for the temporaries of the initialiser.
    #[cold]
    #[inline(never)]
    pub(super) fn super_let(&mut self, m: usize, ext: bool, under: u32) {
        self.g.needs(self.p, crate::mac::SUPERLET);
        self.p += 1;
        let (a, labs) = (self.due(), self.b.labels.len() as u32);
        let first = self.b.locals.len() as u32;
        let node = self.tl.nodes.len() as u32;
        let more = self.tl.longer.len();
        if !self.dr {
            self.let_::<false>();
            self.tl.keep(node);
            self.tl.longer_than_block(more, false);
            return self.outlives(first);
        }
        let (labs, lab) = (if ext { self.d.labs } else { labs }, under == LABT);
        self.d.sup = true;
        self.let_::<true>();
        self.tl.keep(node);
        self.tl.longer_than_block(more, ext);
        self.outlives(first);
        for i in a..self.due() {
            let mut s = self.d.sch[i];
            if s.lim == AROUND && s.own != Own::Part {
                s.own = if ext { Own::Around } else { Own::Value };
            }
            if if ext { labs != self.b.labels.len() as u32 } else { lab } {
                if s.path == NONE {
                    s.path = self.root(s.p, s.ty, COND);
                    self.ev(op::INITP, s.path, 0);
                } else {
                    self.b.paths[s.path as usize].fld = COND;
                }
                self.d.moves += 1;
                s.cond = true;
            }
            s.lim = if ext { self.d.lim } else { m as u32 };
            if !ext {
                (s.tail, s.out) = if lab { (self.d.out.1, self.d.out.0) } else { (under, 0) };
            }
            *self.d.sch.at(i) = s;
        }
    }
    /// In a coroutine: the locals from `first` on are there until the statement around is over, and if that is a `let`,
    /// longer.
    fn outlives(&mut self, first: u32) {
        if self.coro.out != Ty::NONE {
            self.room.coro.kept.extend(first..self.room.b.locals.len() as u32);
        }
    }
    /// The block is over.
    #[inline(never)]
    pub(super) fn end_super(&mut self, m: usize) {
        for s in self.d.sch.from(m) {
            if s.lim == m as u32 {
                s.lim = u32::MAX;
            }
        }
    }
    pub(super) fn due_now(&self) -> Vec<Sch> {
        self.d.sch.to_vec()
    }
    /// Goes back to where `sch` was due and drops all of it since `m`, last what was to live as long as the variables;
    /// returns what was due instead.
    pub(super) fn due_was(&mut self, m: usize, sch: Vec<Sch>) -> Vec<Sch> {
        let new = self.d.sch.put(sch);
        self.leave(m);
        if self.due() > m {
            for s in self.d.sch.from(m) {
                s.lim = u32::MAX;
            }
            self.leave(m);
        }
        new
    }
    pub(super) fn due_again(&mut self, sch: Vec<Sch>) {
        self.d.sch.put(sch);
    }
    /// The value a pattern of a `let` takes apart. With a binding by `ref` in it, it lives as long as the variables.
    pub(super) fn let_scrut(&mut self, e: E, by_ref: bool) -> E {
        self.d.extm = by_ref;
        let e = self.own_temp(e, true);
        self.d.extm = false;
        e
    }

    // ------------------------------------------------------------ patterns
    #[inline]
    pub(super) fn pends(&self) -> usize {
        self.d.pend.len()
    }
    pub(super) fn unpend(&mut self, from: usize) {
        self.d.pend.truncate(from);
    }
    /// Binds `name` (or nothing, if `NONE`) to the value at `e`: a copy for now, since the pattern or a guard may still
    /// fail.
    #[inline(never)]
    pub(super) fn bind_value(&mut self, name: u32, e: E) -> V {
        let src = self.path_at(e);
        if !self.dead {
            self.d.binds = true;
            if src != NONE {
                self.movable(src);
            } else if let L(p, o) = e.v() {
                if mods(e.ty()) == 0 {
                    self.unowned(p, o, e.ty());
                }
            }
            self.d.binds = false;
        }
        let v = self.pre0::<false>(e).v();
        let e = E::new(e.ty(), v);
        let old = self.bound(name);
        let pl = match old {
            Some(x) => {
                self.must(x.ty(), e.ty());
                x.v()
            }
            None => self.storage(e.ty()),
        };
        self.assign(E::new(e.ty(), pl), e);
        if old.is_none() && name != NONE {
            self.push_var(name, e.ty(), pl);
        }
        let p = match pl {
            L(p, _) => p,
            Var(l) => mk(ADDR, l),
            _ => return pl,
        };
        self.d.pend.push(Pend { src, p, ty: e.ty(), sel: vec![], done: false });
        pl
    }
    /// Binds `name` to elements `run` of the array of type `ty` at `o`, as an array `e`.
    #[inline(never)]
    pub(super) fn bind_run(&mut self, name: u32, e: E, o: (Ref, u32), ty: Ty, run: std::ops::Range<u32>) {
        let whole = self.path_of(o.0, o.1, ty);
        if whole != NONE && !self.dead {
            self.movable(whole);
        }
        let n = self.pends();
        self.bind_value(name, e);
        if whole == NONE || self.pends() == n {
            return;
        }
        let Lt::Array(el, _) = self.lk(self.sh(ty)) else {
            unreachable!()
        };
        let x = self.d.pend.pop().unwrap();
        for i in run {
            let src = self.child(whole, i, el, (NOREF, 0));
            self.d.pend.push(Pend { src, ..x.clone() });
        }
    }
    /// Alternative `k` of an inner pattern with alternatives has matched, but the whole may still fail: remembers which
    /// it was.
    pub(super) fn select_alt(&mut self, from: usize, sel: &mut u32, k: u32) {
        if *sel == NONE {
            *sel = self.newlocal(t::USIZE, 0);
        }
        let v = self.imm(k as i64);
        self.set(*sel, v);
        for x in &mut self.d.pend[from..] {
            x.sel.push((*sel, k));
        }
    }
    /// The pattern has matched on this path: its bindings since `from` move their values.
    #[inline(never)]
    pub(super) fn commit(&mut self, from: usize) {
        let mut seen: Vec<Ref> = vec![];
        for i in from..self.pends() {
            let x = self.d.pend[i].clone();
            if x.done {
                continue;
            }
            self.d.pend[i].done = true;
            let copy = if x.src == NONE {
                Answer::Yes
            } else {
                self.builtin(COPY, x.ty)
            };
            self.d.open |= copy == Answer::Maybe;
            if copy != Answer::Yes {
                let tk = self.p.saturating_sub(1);
                if x.sel.is_empty() {
                    self.ev(op::MOVEP, x.src, tk);
                } else if !self.dead {
                    let l = self.label();
                    for &(s, k) in x.sel.iter().rev() {
                        let k = self.imm(k as i64);
                        let c = self.e2(op::EQ, t::USIZE, mk(LOC, s), k);
                        self.br(false, c, l);
                    }
                    // Another alternative may move the same: only one of them does.
                    let other = self.d.pend[from..i].iter().any(|y| y.src == x.src && y.sel != x.sel);
                    self.ev(op::MOVEP, x.src, if other { NONE } else { tk });
                    self.bind(l);
                }
            }
            if seen.contains(&x.p) || !self.nd(x.ty) {
                continue;
            }
            seen.push(x.p);
            let q = match self.b.lroot.get(ri(x.p)) {
                Some(&q) if q != 0 => q - 1,
                _ => self.root(x.p, x.ty, 0),
            };
            self.ev(op::INITP, q, 0);
        }
    }
    /// The bindings since `from` are variables now.
    #[inline(never)]
    pub(super) fn enter(&mut self, from: usize) {
        let l = self.d.pend.split_off(from);
        for (i, x) in l.iter().enumerate() {
            if l[..i].iter().any(|y| y.p == x.p) || !self.nd(x.ty) {
                continue;
            }
            let path = self.b.lroot.get(ri(x.p)).map_or(NONE, |q| q.wrapping_sub(1));
            self.d.sch.push(Sch {
                ty: x.ty,
                p: x.p,
                off: 0,
                path,
                lim: u32::MAX,
                tail: u32::MAX,
                own: Own::Value,
                cond: false,
                out: 0,
            });
        }
    }
    #[inline]
    pub(super) fn matched(&mut self, from: usize) {
        if self.tl_on {
            self.tl.pend = None;
        }
        if self.pends() > from {
            self.commit(from);
            self.enter(from);
        }
    }

    // ------------------------------------------------------------ closures
    /// In a new closure: what it captures by value is path 0, until it is known if it owns that.
    pub(super) fn begin_env(&mut self) {
        self.reset_drops();
        self.new_path(NONE, LIVE_IN, Ty::NONE, (mk(LOC, 0), 0));
        self.d.sch.push(Sch {
            ty: Ty::NONE,
            p: mk(LOC, 0),
            off: 0,
            path: 0,
            lim: u32::MAX,
            tail: u32::MAX,
            own: Own::Env,
            cond: false,
            out: 0,
        });
    }
    /// The place `e` is all of variable `i` of an enclosing body.
    pub(super) fn note_captured(&mut self, i: u32, e: E) {
        let L(p, o) = e.v() else { return };
        if !self.nd(e.ty()) {
            return;
        }
        let q = match self.d.roots.iter().find(|r| r.0 == i) {
            Some(r) => {
                let q = r.1;
                self.seen_at(q, (p, o));
                q
            }
            None => {
                let q = self.new_path(NONE, LIVE_IN, e.ty(), (p, o));
                self.d.roots.push((i, q));
                q
            }
        };
        self.push_rec(p, o, e.ty(), q);
    }
    /// Paths of the body with a place each has been seen at.
    pub(super) fn path_places(&self) -> impl Iterator<Item = (u32, Path, (Ref, u32))> + '_ {
        self.b
            .paths
            .iter()
            .zip(&self.d.at)
            .enumerate()
            .map(|(i, (p, a))| (i as u32, *p, *a))
    }
    /// The outermost value around path `q` that has a `drop` of its own, so is moved as a whole.
    pub(super) fn whole(&self, mut q: u32) -> Option<u32> {
        let mut r = None;
        while q != NONE {
            let x = self.b.paths[q as usize];
            if self.adt_of(self.sh(x.ty)).is_some_and(|d| self.g.adts[d].drop.is_some()) {
                r = Some(q);
            }
            q = x.par;
        }
        r
    }
    /// The fields that lead from the variable to a path.
    pub(super) fn chain(&self, mut q: u32) -> Vec<(u32, Ty)> {
        let mut l = vec![];
        while q != NONE && self.b.paths[q as usize].par != NONE {
            let x = self.b.paths[q as usize];
            l.push((x.fld, x.ty));
            q = x.par;
        }
        l.reverse();
        l
    }
    /// Path `own[k]` is what capture `k` holds by value: a part of the closure, whose type is `clo`.
    pub(super) fn end_env(&mut self, own: &[u32], ways: Vec<Vec<(u32, Ty)>>, clo: Ty, kind: CallBy) {
        // A future owns what it holds.
        let kind = if self.coro.out != Ty::NONE {
            CallBy::FnOnce
        } else {
            kind
        };
        self.d.chains = ways;
        for (k, &q) in own.iter().enumerate() {
            if q != NONE {
                let x = &mut self.b.paths[q as usize];
                (x.par, x.fld) = (0, k as u32);
            }
        }
        self.b.paths[0].ty = clo;
        for n in &mut self.b.nodes {
            if n.ty == Ty::NONE {
                n.ty = if kind == CallBy::FnOnce { clo } else { t::UNIT };
            }
        }
        for i in 0..self.b.insts.len() {
            let x = &mut self.b.insts[i];
            if x.op == op::DROP && x.ty == Ty::NONE {
                if kind == CallBy::FnOnce {
                    x.ty = clo;
                } else {
                    *x = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
                    self.b.ncalls -= 1;
                    self.b.ndrops -= 1;
                }
            }
        }
    }
    /// The value of type `ty` in local `p` is there up to the end of the scope.
    pub(super) fn owe(&mut self, ty: Ty, p: Ref) {
        if self.nd(ty) {
            self.d.sch.push(Sch {
                ty,
                p,
                off: 0,
                path: NONE,
                lim: u32::MAX,
                tail: u32::MAX,
                own: Own::Value,
                cond: false,
                out: 0,
            });
        }
    }
    /// `f`, for which nothing is due.
    pub(super) fn unowing(&mut self, f: impl FnOnce(&mut Self)) {
        let l = self.d.sch.put(vec![]);
        f(self);
        self.d.sch.put(l);
    }
    /// After a call by value of the callable at `p`: only an instance knows if the closure has dropped what it holds.
    /// `end_let` for a value that is already at `v`.
    pub(super) fn end_let_of(&mut self, m: usize, old: (u32, u32), ty: Ty, v: V) {
        if let (true, L(p, off)) = (
            self.unw && self.nd(ty),
            match v {
                Var(l) => L(mk(ADDR, l), 0),
                v => v,
            },
        ) {
            self.d.newest = Some(Node { ty, p, off, x: 0, b: NONE, up: 0 });
        }
        self.end_let(m, old);
        self.d.newest = None;
    }
    pub(super) fn owe_callee(&mut self, ty: Ty, p: Ref) {
        if self.unw && self.nd(ty) {
            self.d.more = vec![Node { ty, p, off: 0, x: DF_ONCE as u32, b: NONE, up: 0 }];
        }
    }
    pub(super) fn drop_callee(&mut self, ty: Ty, p: Ref) {
        self.d.more.clear();
        if self.nd(ty) {
            self.drop_at(ty, p, 0, NONE, DF_ONCE);
        }
    }

    // ------------------------------------------------------------ elaboration
    /// By root path: is there anywhere a reference to the value or a part of it, through which it may become another
    /// variant?
    fn lent_out(&self) -> Vec<bool> {
        let b = &self.b;
        let mut lent = vec![false; b.paths.len()];
        // Which root the address that an instruction gives belongs to.
        let mut of = vec![NONE; b.insts.len()];
        let mut extra = b.extra.clone();
        for (n, i) in b.insts.iter().enumerate() {
            let root = |of: &[u32], r: Ref| match rk(r) {
                _ if r == NOREF => NONE,
                TMP => of[ri(r)],
                LOC | ADDR => b.lroot.get(ri(r)).map_or(NONE, |q| q.wrapping_sub(1)),
                _ => NONE,
            };
            match i.op {
                op::FIELD | op::PADD | op::ELEM => of[n] = root(&of, i.a),
                // What a box in it points to is a part of it.
                op::LOAD if i.ty == Ty::NONE || i.ty == t::USIZE || mods(i.ty) != 0 => of[n] = root(&of, i.a),
                op::LOAD
                | op::COPY
                | op::ISVAR
                | op::DISC
                | op::SETVAR
                | op::DROP
                | op::INITP
                | op::MOVEP
                | op::VARP => {}
                op::STORE => {
                    let q = root(&of, i.b);
                    if q != NONE {
                        lent[q as usize] = true;
                    }
                }
                _ => crate::inline::each_ref(&mut i.clone(), &mut extra, |r| {
                    let q = root(&of, *r);
                    if q != NONE {
                        lent[q as usize] = true;
                    }
                }),
            }
        }
        lent
    }
    /// Takes away the moves whose types turned out to be `Copy`: `if let Ok(n) = r { f(n) }`, where only the call says
    /// what `n` is.
    #[cold]
    #[inline(never)]
    fn only_copied(&mut self) {
        for i in 0..self.b.insts.len() {
            let x = self.b.insts[i];
            if x.op == op::MOVEP && x.b != NONE && self.builtin(COPY, self.b.paths[x.a as usize].ty) == Answer::Yes {
                let x = &mut self.b.insts[i];
                (x.op, x.a, x.b) = (op::NOP, 0, 0);
            }
        }
    }
    /// Decides for every `DROP` what is left to drop there: a forward dataflow over the finished IR.
    #[inline(never)]
    pub(super) fn elab(&mut self) {
        if self.b.ndrops == 0 && self.b.due.is_empty() {
            return;
        }
        if self.d.moves == 0 {
            for n in &mut self.b.nodes {
                n.b = NONE;
            }
            return;
        }
        if self.d.open {
            self.only_copied();
        }
        let np = self.b.paths.len();
        // A value with a `drop` of its own is there as a whole or not at all: its fields may have paths too, but they
        // are no parts. Whoever assigns to one finds it there.
        let solid: Vec<bool> = self
            .b
            .paths
            .iter()
            .map(|x| x.ty != Ty::NONE && self.solid(self.sh(x.ty)))
            .collect();
        let elem: Vec<bool> = self
            .b
            .paths
            .iter()
            .map(|x| {
                x.par != NONE && {
                    let t = self.sh(self.b.paths[x.par as usize].ty);
                    t != Ty::NONE && mods(t) == 0 && matches!(self.lk(t), Lt::Array(..))
                }
            })
            .collect();
        let (strict, mut ghost, mut ghosts) = (self.g.strict.peek(), false, Vec::<u32>::new());
        let b = &mut self.room.b;
        let mut inner = vec![false; np];
        for q in 0..np {
            let p = b.paths[q].par;
            inner[q] = p != NONE && (solid[p as usize] || inner[p as usize]);
        }
        // Elements of arrays that are never moved are part of the runs between those that are, and what is only looked
        // at is no part of its own either.
        let (mut used, mut own) = (vec![false; np], vec![false; np]);
        let up = |l: &mut Vec<bool>, mut q: u32| {
            while q != NONE && !l[q as usize] {
                l[q as usize] = true;
                q = b.paths[q as usize].par;
            }
        };
        for x in &b.insts {
            match x.op {
                op::MOVEP => {
                    up(&mut used, x.a);
                    up(&mut own, x.a);
                }
                op::INITP | op::VARP => up(&mut own, x.a),
                op::DROP => up(&mut own, x.b),
                _ => {}
            }
        }
        for n in &b.nodes {
            up(&mut own, n.b);
        }
        let idle: Vec<bool> = (0..np).map(|q| if elem[q] { !used[q] } else { !own[q] }).collect();
        let w = np.div_ceil(64);
        // With many paths, flags may have to speak for what is there (`budget`); then the state also tells of which
        // paths the flag says nothing.
        let much = np > FEW && self.room.coro.out == Ty::NONE;
        let sw = if much { 3 * w } else { 2 * w };
        // Parts of each path, in the order made: parents come first.
        let (mut first, mut next) = (vec![NONE; np], vec![NONE; np]);
        for q in (0..np).rev() {
            let p = b.paths[q].par;
            if p != NONE && !solid[p as usize] && !idle[q] {
                next[q] = first[p as usize];
                first[p as usize] = q as u32;
            }
        }
        // The state: bit sets of paths that may be there and that may be gone.
        let set = |s: &mut [u64], q: u32, on: bool| {
            let m = 1u64 << (q & 63);
            if on {
                s[q as usize / 64] |= m;
            } else {
                s[q as usize / 64] &= !m;
            }
        };
        let has = |s: &[u64], q: u32| s[q as usize / 64] >> (q & 63) & 1 != 0;
        // `q` is there from now on, or gone; `told`: do the flags know? Only `INITP` and `MOVEP` tell them.
        let put = |s: &mut [u64], q: u32, on: bool, told: bool| {
            set(s, q, on);
            set(&mut s[w..], q, !on);
            if much {
                set(&mut s[2 * w..], q, !told);
            }
        };
        let mut todo = vec![];
        let mut below = |q: u32, f: &mut dyn FnMut(u32)| {
            todo.push(q);
            while let Some(q) = todo.pop() {
                f(q);
                let mut c = first[q as usize];
                while c != NONE {
                    todo.push(c);
                    c = next[c as usize];
                }
            }
        };
        let mut entry = vec![0u64; sw];
        for q in 0..np as u32 {
            let x = b.paths[q as usize];
            let on = if x.par == NONE {
                x.fld == LIVE_IN
            } else {
                has(&entry, x.par)
            };
            let told = much && matches!(b.paths[root_of(b, q) as usize].fld, LIVE_IN | COND);
            put(&mut entry, q, on, told);
        }
        let mut nd = 0;
        let evs: Vec<u32> = (0..b.insts.len() as u32)
            .filter(|&i| {
                while b.due.get(nd).is_some_and(|d| d.0 < i) {
                    nd += 1;
                }
                b.due.get(nd).is_some_and(|d| d.0 == i)
                    || matches!(
                        b.insts[i as usize].op,
                        op::LABEL
                            | op::JMP
                            | op::BRT
                            | op::BRF
                            | op::YIELD
                            | op::RET
                            | op::RETG
                            | op::TRAP
                            | op::INITP
                            | op::MOVEP
                            | op::VARP
                            | op::DROP
                    )
                    || strict && b.insts[i as usize].op == op::NOP
            })
            .collect();
        let (mut nodes, mut due, mut chain, mut sets): (
            Vec<Node>,
            Vec<(u32, u32)>,
            Chain,
            std::collections::HashMap<Vec<(u32, u32)>, u32>,
        ) = Default::default();
        let label = |b: &Body, mut l: u32| {
            while b.labels[l as usize].alias != 0 {
                l = b.labels[l as usize].alias;
            }
            l as usize
        };
        let mut at = vec![0u64; sw * b.labels.len()];
        let mut reached = vec![false; b.labels.len()];
        let mut flag = vec![NONE; np];
        let mut late: Vec<(u32, u32)> = vec![];
        let lent = if evs.iter().any(|&i| self.b.insts[i as usize].op == op::VARP) {
            self.lent_out()
        } else {
            vec![]
        };
        let b = &mut self.room.b;
        let known = |b: &Body, mut q: u32| {
            while b.paths[q as usize].par != NONE {
                q = b.paths[q as usize].par;
            }
            !lent[q as usize]
        };
        // What a panic finds: room for the state, and for the nodes.
        let (mut then, mut ns): (Vec<u64>, Vec<Node>) = (vec![], vec![]);
        // The nodes of the last entry of `due`, the lowest first: each with its path if what is left of it depends on
        // that, and how many of `chain` there are up to it. Only from the first one on that is another now, or whose
        // path has changed since, is it worked out again.
        let mut run: Vec<(u32, u32, u32)> = vec![];
        // The state that it was found with, the place of each node in `run`, the lowest one with a path, and those with
        // `N_TO`.
        let (mut was, mut place, mut lowest, mut tos) =
            (vec![0u64; sw], vec![NONE; b.nodes.len()], vec![NONE; np], Vec::<usize>::new());
        let mut fresh: Vec<u32> = vec![];
        // If values far down are moved again and again, all above them would be written anew each time. When that has
        // become too much (`budget`), flags say from then on which values are there, and a list depends on what is due
        // alone. Not where a pattern decides which parts there are, nor where the flag says nothing: before the first
        // `INITP`, after a `DROP`, and for what the instruction itself is about, which is gone or already new for a
        // panic in it.
        let mut budget = 2048 + 8 * evs.len();
        let (mut soft, mut mask): (Vec<bool>, Vec<u64>) = (vec![], vec![0; w]);
        let mut last = false;
        // Paths from the root down with their state, `ST_*` or a flag, without those that are as their parents are.
        // Empty if nothing is there.
        fn walk(q: u32, l: &mut Vec<(u32, u32)>, st: &dyn Fn(u32) -> u32, first: &[u32], next: &[u32]) {
            let s = st(q);
            let k = l.len();
            l.push((q, s));
            let mut c = first[q as usize];
            while c != NONE {
                walk(c, l, st, first, next);
                c = next[c as usize];
            }
            if s != 0 && l[k..].iter().all(|x| x.1 == s) {
                l.truncate(k + 1);
            }
        }
        macro_rules! left {
            ($q:expr, $cur:expr, $soft:expr) => {{
                let mut l: Vec<(u32, u32)> = vec![];
                walk(
                    $q,
                    &mut l,
                    &|q| {
                        if $soft(&$cur, q) {
                            0
                        } else if !has(&$cur, q) {
                            ST_DEAD
                        } else if !has(&$cur[w..], q) {
                            ST_LIVE
                        } else {
                            0
                        }
                    },
                    &first,
                    &next,
                );
                if l.iter().all(|x| x.1 == ST_DEAD) {
                    l.clear();
                }
                for x in &mut l {
                    if x.1 == 0 {
                        if flag[x.0 as usize] == NONE {
                            let mut r = x.0;
                            while b.paths[r as usize].par != NONE {
                                r = b.paths[r as usize].par;
                            }
                            let kind = match b.paths[r as usize].fld {
                                LIVE_IN => 2,
                                COND => 1,
                                _ => 0,
                            };
                            flag[x.0 as usize] = b.locals.len() as u32;
                            b.locals.push(Local {
                                ty: b.paths[x.0 as usize].ty,
                                start: 0,
                                end: u32::MAX,
                                weight: 1,
                                call_s: 0,
                                call_e: 0,
                                last_mod: 0,
                                loopid: 0,
                                depth: kind,
                                flags: MEM | DFLAG,
                                gap: [0; 2],
                            });
                        }
                        x.1 = flag[x.0 as usize];
                    }
                }
                l
            }};
        }
        loop {
            let mut again = false;
            let mut seen = vec![false; b.labels.len()];
            let mut cur = entry.clone();
            let mut live = true;
            let mut nd = 0;
            for &i in &evs {
                let x = b.insts[i as usize];
                let join = |at: &mut Vec<u64>, reached: &mut Vec<bool>, l: usize, cur: &[u64]| {
                    let mut grew = !reached[l];
                    reached[l] = true;
                    for (a, c) in at[sw * l..sw * (l + 1)].iter_mut().zip(cur) {
                        grew |= *c & !*a != 0;
                        *a |= *c;
                    }
                    grew
                };
                while b.due.get(nd).is_some_and(|d| d.0 < i) {
                    nd += 1;
                }
                // Often nothing has changed since the last entry.
                if last
                    && live
                    && b.due.get(nd).is_some_and(|d| {
                        d.0 == i
                            && !((x.op != op::DROP || x.b == NONE)
                                && tos.is_empty()
                                && run.last().map_or(NONE, |r| r.0) == d.1
                                && was == cur)
                    })
                {
                    // What a drop is about is gone if it panics, or the new value is there instead.
                    then.clone_from(&cur);
                    let cur = &mut then;
                    if x.op == op::DROP && x.b != NONE {
                        below(x.b, &mut |q| put(cur, q, false, false));
                    }
                    let cut = |run: &mut Vec<(u32, u32, u32)>, lowest: &mut Vec<u32>, k: usize| {
                        for (i, r) in run.drain(k..).enumerate() {
                            if r.1 != NONE && lowest[r.1 as usize] == (k + i) as u32 {
                                lowest[r.1 as usize] = NONE;
                            }
                        }
                    };
                    // Parameters of an `async fn` are parts of what the future holds, which is due below them: one more
                    // or less of them is a change there.
                    let asy = self.room.coro.out != Ty::NONE;
                    let around = |q: u32, lowest: &[u32]| {
                        let (mut q, mut k) = (q, usize::MAX);
                        while q != NONE {
                            q = b.paths[q as usize].par;
                            if q != NONE {
                                k = k.min(lowest[q as usize] as usize);
                            }
                        }
                        k
                    };
                    fresh.clear();
                    let mut top = b.due[nd].1;
                    while top != NONE && run.get(place[top as usize] as usize).is_none_or(|r| r.0 != top) {
                        fresh.push(top);
                        top = b.nodes[top as usize].up;
                    }
                    let mut k0 = usize::MAX;
                    let mut k = if top == NONE {
                        0
                    } else {
                        place[top as usize] as usize + 1
                    };
                    if asy {
                        for r in run[k..].iter().map(|r| r.1).chain(fresh.iter().map(|n| b.nodes[*n as usize].b)) {
                            k0 = k0.min(around(r, &lowest));
                        }
                    }
                    cut(&mut run, &mut lowest, k);
                    while tos.last().is_some_and(|t| *t >= k) {
                        tos.pop();
                    }
                    k = k.min(k0);
                    for n in tos.iter().map(|t| run[*t].0).chain(fresh.iter().copied()) {
                        let n = b.nodes[n as usize];
                        if n.x & N_TO != 0 && n.b != NONE {
                            below(n.b, &mut |q| put(cur, q, true, false));
                        }
                    }
                    if budget == 0 && much && soft.is_empty() {
                        (soft, k) = (by_flag(b), 0);
                        for q in 0..np {
                            if soft[q] {
                                set(&mut mask, q as u32, true);
                            }
                        }
                    }
                    for (i, (a, c)) in was.iter().zip(&*cur).enumerate() {
                        let mut d = (a ^ c)
                            & if i >= 2 * w {
                                mask[i - 2 * w]
                            } else if much {
                                !mask[i % w] | cur[2 * w + i % w]
                            } else {
                                !0
                            };
                        while d != 0 {
                            let mut q = (i % w * 64) as u32 + d.trailing_zeros();
                            d &= d - 1;
                            while q != NONE {
                                k = k.min(lowest[q as usize] as usize);
                                q = b.paths[q as usize].par;
                            }
                        }
                    }
                    was.clone_from(cur);
                    fresh.extend(run[k..].iter().rev().map(|r| r.0));
                    cut(&mut run, &mut lowest, k);
                    while tos.last().is_some_and(|t| *t >= k) {
                        tos.pop();
                    }
                    let base = run.last().map_or(0, |r| r.2 as usize);
                    ns.clear();
                    let mut parts = fresh.len();
                    let by = |cur: &[u64], q: u32| !soft.is_empty() && soft[q as usize] && !has(&cur[2 * w..], q);
                    // The highest first.
                    for n in &mut fresh {
                        let (id, mut x) = (*n, Node { up: 0, ..b.nodes[*n as usize] });
                        let path = if x.x != 0 || x.b == NONE || inner[x.b as usize] {
                            NONE
                        } else {
                            x.b
                        };
                        x.b = NONE;
                        let mut there = true;
                        if path != NONE {
                            let l = left!(path, cur, by);
                            parts += l.len();
                            if asy {
                                below(path, &mut |q| put(cur, q, false, false));
                            }
                            if l.len() == 1 && l[0].1 != ST_LIVE {
                                (x.x, x.b) = (DF_FLAG as u32, l[0].1);
                            } else if l.len() > 1 {
                                let at = match sets.get(&l) {
                                    Some(s) => *s,
                                    None => {
                                        let at = b.extra.len() as u32;
                                        b.extra.push(l.len() as u32);
                                        for x in &l {
                                            b.extra.extend([x.0, x.1]);
                                        }
                                        sets.insert(l.clone(), at);
                                        at
                                    }
                                };
                                (x.x, x.b) = (DF_OPEN as u32, at);
                            }
                            there = !l.is_empty();
                        }
                        if there {
                            ns.push(x);
                        }
                        run.push((id, path, ns.len() as u32));
                    }
                    if soft.is_empty() {
                        budget = budget.saturating_sub(parts);
                    }
                    // Now the lowest first, and counted from there.
                    ns.reverse();
                    run[k..].reverse();
                    let n = ns.len() as u32;
                    for i in k..run.len() {
                        let above = run.get(i + 1).map_or(0, |r| r.2);
                        let (id, path, _) = run[i];
                        run[i].2 = base as u32 + n - above;
                        place[id as usize] = i as u32;
                        if path != NONE && lowest[path as usize] == NONE {
                            lowest[path as usize] = i as u32;
                        }
                        if b.nodes[id as usize].x & N_TO != 0 {
                            tos.push(i);
                        }
                    }
                    let top = chain.set(&mut nodes, base, &ns);
                    if due.last().map_or(NONE, |d| d.1) != top {
                        due.push((i, top));
                    }
                }
                match x.op {
                    _ if live
                        && !matches!(
                            x.op,
                            op::LABEL
                                | op::JMP
                                | op::BRT
                                | op::BRF
                                | op::YIELD
                                | op::RET
                                | op::RETG
                                | op::TRAP
                                | op::INITP
                                | op::MOVEP
                                | op::VARP
                                | op::DROP
                        ) => {}
                    op::LABEL => {
                        let l = label(b, x.a);
                        if live {
                            join(&mut at, &mut reached, l, &cur);
                        }
                        seen[l] = true;
                        live = reached[l];
                        cur.copy_from_slice(&at[sw * l..sw * (l + 1)]);
                        ghost = false;
                    }
                    // A branch that is not taken: what would be dropped there, see `mention`.
                    op::NOP if !live => ghost = x.x == DEADB,
                    _ if !live && ghost => match x.op {
                        op::INITP | op::MOVEP => {
                            let on = x.op == op::INITP;
                            below(x.a, &mut |q| put(&mut cur, q, on, true));
                        }
                        op::DROP => {
                            if last {
                                let mut there = x.b == NONE;
                                if x.b != NONE {
                                    below(x.b, &mut |q| there |= has(&cur, q));
                                }
                                if there {
                                    ghosts.push(i);
                                }
                                late.push((i, NONE));
                            }
                            if x.b != NONE {
                                below(x.b, &mut |q| put(&mut cur, q, false, false));
                            }
                        }
                        op::JMP | op::RET | op::RETG | op::TRAP => ghost = false,
                        _ => {}
                    },
                    _ if !live => {
                        if last && x.op == op::DROP {
                            late.push((i, NONE));
                        }
                    }
                    op::JMP | op::BRT | op::BRF | op::YIELD => {
                        let l = label(b, if matches!(x.op, op::JMP | op::YIELD) { x.a } else { x.b });
                        if join(&mut at, &mut reached, l, &cur) && seen[l] {
                            again = true;
                        }
                        live = x.op != op::JMP;
                    }
                    op::RET | op::RETG | op::TRAP => live = false,
                    op::INITP => {
                        below(x.a, &mut |q| put(&mut cur, q, true, true));
                    }
                    op::VARP => {
                        if known(b, x.a) {
                            // Parts of other variants are neither there nor gone.
                            let v = &self.g.variants[(x.b & !(1 << 31)) as usize];
                            let mut c = first[x.a as usize];
                            while c != NONE {
                                if (b.paths[c as usize].fld.wrapping_sub(v.fields) < v.nfields) == (x.b >> 31 != 0) {
                                    let (a, u) = cur.split_at_mut(w);
                                    below(c, &mut |q| {
                                        set(a, q, false);
                                        set(u, q, false);
                                    });
                                }
                                c = next[c as usize];
                            }
                        }
                    }
                    op::MOVEP => {
                        if last && x.b != NONE {
                            let mut gone = false;
                            below(x.a, &mut |q| gone |= has(&cur[w..], q));
                            if gone {
                                late.push((i, x.a));
                            }
                        }
                        below(x.a, &mut |q| put(&mut cur, q, false, true));
                    }
                    _ => {
                        if x.b == NONE || inner[x.b as usize] {
                            continue;
                        }
                        if last {
                            let l = left!(x.b, cur, |_: &[u64], _| false);
                            if l.is_empty() {
                                late.push((i, NONE));
                            } else if l.len() > 1 || l[0].1 != ST_LIVE {
                                let y = &mut b.insts[i as usize];
                                if l.len() == 1 {
                                    (y.x, y.b) = (y.x | DF_FLAG, l[0].1);
                                } else {
                                    (y.x, y.b) = (y.x | DF_OPEN, b.extra.len() as u32);
                                    b.extra.push(l.len() as u32);
                                    for x in l {
                                        b.extra.extend([x.0, x.1]);
                                    }
                                }
                            }
                        }
                        below(x.b, &mut |q| put(&mut cur, q, false, false));
                    }
                }
            }
            if last {
                break;
            }
            last = !again;
        }
        (b.nodes, b.due) = (nodes, due);
        // Flags change with their values; everything else has done its duty.
        let mut k = 0;
        for &i in &evs {
            let x = b.insts[i as usize];
            if !matches!(x.op, op::INITP | op::MOVEP | op::VARP) {
                continue;
            }
            let mut l = vec![];
            if x.op != op::VARP {
                below(x.a, &mut |q| {
                    if flag[q as usize] != NONE {
                        l.push(flag[q as usize]);
                    }
                });
            }
            let on = (x.op == op::INITP) as u16;
            let y = &mut b.insts[i as usize];
            match l[..] {
                [] => (y.op, y.a, y.b) = (op::NOP, 0, 0),
                [f] => (y.op, y.x, y.a, y.b) = (op::DSET, on, f, 0),
                _ => {
                    (y.op, y.x, y.a, y.b) = (op::DSET, on, b.extra.len() as u32, l.len() as u32);
                    b.extra.extend(l);
                }
            }
            // Both are in the order of the instructions.
            while late.get(k).is_some_and(|z| z.0 < i) {
                k += 1;
            }
            if late.get(k).is_some_and(|z| z.0 == i) {
                late[k].0 = x.b | 1 << 31;
                k += 1;
            }
        }
        for (i, q) in late {
            if q != NONE {
                let ty = self.b.paths[q as usize].ty;
                if self.builtin(COPY, ty) == Answer::No {
                    if self.is_var(self.sh(ty)) {
                        fail(i & !(1 << 31), "type annotations needed");
                    }
                    self.tell_later(i & !(1 << 31), "use of moved value".into());
                }
                continue;
            }
            let x = &mut self.b.insts[i as usize];
            let a = x.a;
            *x = if ghosts.contains(&i) {
                Inst { op: op::NOP, uses: 0, x: DEADD, ty: x.ty, a: 0, b: 0 }
            } else {
                Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 }
            };
            if rk(a) == TMP {
                let y = &mut self.b.insts[ri(a)];
                if y.uses != 255 {
                    y.uses -= 1;
                }
            }
            self.b.ncalls -= 1;
            self.b.ndrops -= 1;
        }
    }
}
