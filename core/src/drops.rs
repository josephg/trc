//! What is dropped where. While a body is read, a stack says which values are due; every way out of a scope emits a
//! `DROP` for each. For values that can be moved in parts or on some paths only, `INITP` and `MOVEP` say where that
//! happens, and `elab` works out from the finished IR what is left at each `DROP`: all, nothing, or what a flag says.
//! See docs/design/drop.md. In a crate without an impl of `Drop` (`Fx::dr`), nothing of this ever happens.
use super::*;
use crate::util::{Buckets, Settled};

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
    fn truncate(&mut self, n: usize) {
        self.same = self.same.min(n);
        self.l.truncate(n);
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
 // `Path::fld` of a root: there from the start
 // may never come to be

impl Fx<'_> {
    #[inline]
    pub(super) fn due(&self) -> usize {
        self.d.sch.len()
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
                let Some(c) = self.own_closure(t) else {
                    return self.g.needs_drop(t);
                };
                // What it keeps while it rests is known when its body is written.
                c.kind.is_block() || c.caps.iter().any(|c| self.nd(*c))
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

    // ------------------------------------------------------------ what is due
    /// Behind each instruction, in a body that may own something: if a panic may come out of it, notes what is to be
    /// dropped then.
    #[inline]
    pub(super) fn may_unwind(&mut self, o: Op) {
        if o.may_panic()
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
    fn due_at(&mut self, i: u32, top: u32) {
        if top != NONE
            || self.b.due.last().is_some_and(|d| d.1 != NONE)
            || !self.b.paths.is_empty() && !self.b.due.is_empty()
        {
            self.b.due.push((i, top));
        }
    }

    // ------------------------------------------------------------ let

    // ------------------------------------------------------------ patterns

    // ------------------------------------------------------------ closures

    // ------------------------------------------------------------ elaboration
}
