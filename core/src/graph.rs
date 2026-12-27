//! From the trail of a body (`trail.rs`) to a graph of blocks, as rustc's MIR is one, whose statements use, move,
//! borrow or set places. `borrowck.rs` checks it.
use super::{trail::*, *};
use crate::lex::Token;
use crate::util::Buckets;

type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
type HashSet<K> = std::collections::HashSet<K, crate::glob::Bh>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Copy,
    Move,
    Ref,
    Mut,
    /// Which variant is it?
    Look,
    /// A variable begins, with a value or without.
    Let,
    Live,
    Set,
    /// The event `node` of the trail happens, if `Maker::notes` is set: values go from one place to another.
    Note,
    /// The variable is at its end.
    Dead,
}
#[derive(Clone, Copy, Debug)]
pub struct St {
    pub tk: u32,
    pub what: Do,
    pub node: u32,
    /// A closure captures the place.
    pub clo: bool,
    /// A `&mut` that is made for a call: until that begins it only reserves the place.
    pub two: bool,
}
/// Its statements are from `start` to `end`. `seen`: a way leads here.
#[derive(Clone, Copy)]
pub struct Block {
    pub start: u32,
    pub end: u32,
    pub seen: bool,
}
/// A fn, or a closure in it.
#[derive(Default)]
pub struct Graph {
    pub id: u32,
    pub sts: Vec<St>,
    pub blocks: Vec<Block>,
    pub edges: Vec<(u32, u32)>,
    /// The blocks in the order of their statements.
    pub order: Vec<u32>,
    /// A closure with `move`.
    pub mv: bool,
    /// The body of an `async move` block, or of a `move` closure of which only `FnOnce` is asked: what it captures ends
    /// with it.
    pub keeps: bool,
    /// The body of an `async` closure: it takes the parameters of that, and borrows the rest.
    pub asy: bool,
    /// The blocks from which the flow never gets to the end of the body: a call that does not return, a loop without
    /// `break`.
    pub lost: Vec<u32>,
    /// What it changes behind a pointer that it captures: whether it may is told in it, not where it stands.
    pub behind: Vec<u32>,
}
impl Graph {
    fn new(id: u32, x: u8) -> Self {
        let mut g = Graph { id, mv: x == 1, asy: x == OF_ASYNC, ..Default::default() };
        g.blocks.push(Block { start: 0, end: NONE, seen: true });
        g.order.push(0);
        g
    }
    /// Its loops: the statement before the first one and that after the last, counted from 1 on.
    pub fn back(&self, l: &mut Vec<(u32, u32)>) {
        for (a, b) in &self.edges {
            let (a, b) = (&self.blocks[*a as usize], &self.blocks[*b as usize]);
            if b.start < a.end || b.start == a.end && b.end <= b.start {
                l.push((b.start, a.end + 1));
            }
        }
    }
    /// The graph of a body, in the memory of the one before.
    fn anew(mut self) -> Self {
        self.sts.clear();
        self.blocks.clear();
        self.lost.clear();
        self.edges.clear();
        self.order.clear();
        self.behind.clear();
        (self.id, self.mv, self.asy, self.keeps) = (0, false, false, false);
        self.blocks.push(Block { start: 0, end: NONE, seen: true });
        self.order.push(0);
        self
    }
}
/// What `Maker::flow` works with.
#[derive(Default)]
pub struct Flows {
    /// Where the blocks go on from block `i`: `next[first[i]..first[i + 1]]`.
    pub first: Vec<u32>,
    pub next: Vec<u32>,
    /// Per block the state it begins with, and whether it is reached and to be looked at again.
    pub states: Vec<u64>,
    pub seen: Vec<bool>,
    pub todo: Vec<bool>,
    pub now: Vec<u64>,
    /// Per place its bit, or `NONE`.
    pub of: Vec<u32>,
}

/// A branching, a loop or a block that can be left.
#[derive(Default)]
struct Frame {
    /// Where all ways meet; of a loop, where they leave it.
    end: u32,
    head: u32,
    /// The blocks from which the next arm is reached.
    from: Vec<u32>,
    /// Something in the loop leaves it.
    left: bool,
    /// How many variables there were in `Maker::scope`, and values in `Maker::brief`.
    vars: usize,
    brief: usize,
    /// What the first arm of a `match` tests was looked at before the ways part, once for all arms.
    looked: Option<u32>,
}
/// What nobody may change while a guard is read.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Held {
    /// The arms look at the place, or it is a pointer on the way there: rustc's shallow fake borrow.
    Looked,
    /// The arm binds its value, or an own `Deref` was called on it to look at it.
    Lent,
}
/// A condition was read up to the event `at`: the blocks from which it goes on if it holds, and if not.
#[derive(Default)]
struct Cond {
    yes: Vec<u32>,
    no: Vec<u32>,
    at: u32,
}
/// A value without a name that ends before the body does.
struct Brief {
    node: u32,
    /// How many variables there were when it began: those that came later end earlier.
    after: u32,
}
/// What is outside of a closure while that is read.
struct Out {
    gr: Graph,
    cur: u32,
    dead: bool,
    frames: Vec<Frame>,
    exits: Vec<usize>,
    scope: Vec<u32>,
    brief: Vec<Brief>,
    tk: u32,
}

/// What only a body needs that has to be read, in the memory of those before.
#[derive(Default)]
pub struct Work {
    pub gr: Graph,
    /// The block that is written; `dead`: no way leads here.
    cur: u32,
    dead: bool,
    frames: Vec<Frame>,
    /// Which of them can be left, by `Ev::node`.
    exits: Vec<usize>,
    outs: Vec<Out>,
    cond: Cond,
    /// Of each `&&` and `||` that is read: is it `&&`, and from where the left side decides.
    logic: Vec<(bool, Vec<u32>)>,
    /// Per pattern with alternatives, the block before them and the one after.
    alts: Vec<(u32, u32)>,
    /// Where conditions may have failed: the event and the blocks.
    fails: Vec<(u32, Vec<u32>)>,
    /// The block before the pattern that is read.
    before: u32,
    /// What that takes, from this statement on; what of it is moved after the guard; what it binds.
    arm: usize,
    /// The block of that.
    first: u32,
    last: u32,
    kept: Vec<(u32, St)>,
    /// The ways between the blocks of the pattern, if it has alternatives.
    shape: Vec<(u32, u32)>,
    bound: Vec<u32>,
    /// The places that it has looked at last.
    tested: Vec<u32>,
    /// What the pattern tests that begins behind this event, and where.
    opening: Vec<(u32, u32)>,
    /// What the pattern of an arm has bound while its guard is read.
    pub guard: Vec<u32>,
    /// Around the event: per guard how many closures it is in, what else it must leave alone, from where in `held` on,
    /// and of which `match` it is.
    guards: Vec<(usize, usize, u32)>,
    /// How much there was of `brief` when each began.
    guard_briefs: Vec<usize>,
    held: Vec<(u32, Held)>,
    /// What the guards of a `match` must leave alone as its arms look at it.
    looked: HashMap<u32, Vec<(u32, Held)>>,
    pub done: Vec<Graph>,
    pub flow: Flows,
    pub look: Option<Box<loans::Look>>,
    /// What `regions.rs` found, for who asks next.
    pub lives: Option<regions::Lives>,
    /// Errors that depend on nothing that comes before them: where and what.
    pub early: Vec<(u32, String)>,
    /// What `straight.rs` works with.
    pub ways: straight::Ways,
    /// What is not understood: no error of this body counts.
    pub gaps: Vec<(u32, &'static str)>,
    /// See `Maker::met`.
    met: u32,
    /// With `notes`: the variables that there are now.
    scope: Vec<u32>,
    /// The same of `Trail::brief`.
    brief: Vec<Brief>,
    /// At which event each of those ends first. The variables from .. to, and at which event they end.
    ends: HashMap<u32, u32>,
    dead_at: Vec<(u32, u32, u32)>,
    /// There is something in it.
    pub used: bool,
}
impl Work {
    fn clear(&mut self) {
        let gr = self.done.pop().unwrap_or_default();
        self.done.clear();
        *self = Work {
            gr: gr.anew(),
            met: NONE,
            done: std::mem::take(&mut self.done),
            frames: std::mem::take(&mut self.frames),
            bound: std::mem::take(&mut self.bound),
            flow: std::mem::take(&mut self.flow),
            look: self.look.take(),
            ways: std::mem::take(&mut self.ways),
            ..Default::default()
        };
        self.frames.clear();
    }
}

pub struct Maker<'a, 'g> {
    pub fx: &'a mut Fx<'g>,
    pub g: &'g G,
    /// The signature whose types get their lifetimes now, see `Maker::projected`.
    pub(super) given: Option<std::rc::Rc<super::lifetimes::Sig>>,
    pub nodes: Vec<Place>,
    pub w: Box<Work>,
    /// Does a pattern name elements of an array?
    parts: bool,
    /// Does a place ask for `'static`?
    pub asks: bool,
    /// No event asks anything of a lifetime, see `Maker::asks_not`.
    pub quiet: bool,
    /// A value goes where the type binds other lifetimes, see `binds_others`.
    pub binds: bool,
    /// How many associated types are being looked up, one in another.
    pub deep: u32,
    /// Is there a bound on a type that has an impl, as `where Vec<&'a T>: Tr`? See `Maker::by_impls`.
    pub shadowed: bool,
    /// Are the ways of values written too, and the ends of variables?
    pub notes: bool,
    /// While a closure is looked at: `Maker::kept_by`.
    pub inner: Option<(u32, Vec<u32>)>,
    /// `relate`: only what is a subtype goes where a type is asked for, nothing that is coerced to it.
    pub exact: bool,
}

impl<'a, 'g> Maker<'a, 'g> {
    pub fn new(fx: &'a mut Fx<'g>) -> Self {
        let (nodes, g) = (std::mem::take(&mut fx.tl.nodes), fx.g);
        let w = fx.tl.spare.take().unwrap_or_else(|| {
            let mut w = Box::<Work>::default();
            w.clear();
            w
        });
        let mut m = Maker {
            fx,
            g,
            nodes,
            w,
            quiet: false,
            binds: false,
            parts: false,
            asks: false,
            given: None,
            deep: 0,
            shadowed: false,
            notes: false,
            inner: None,
            exact: false,
        };
        m.types();
        if !m.fx.tl.holds.is_empty() {
            m.fill_holds();
        }
        m.notes = m.fx.tl.clos != 0;
        m
    }
    /// Reads the whole trail.
    pub fn read(&mut self) {
        self.w.used = true;
        let l = std::mem::take(&mut self.fx.tl.l);
        self.w.scope.clear();
        self.w.brief.clear();
        if self.notes {
            for i in 0..self.fx.tl.params.len() {
                let n = self.root(self.fx.tl.params[i].1);
                self.w.scope.push(n);
            }
        }
        if self.notes {
            self.ends_of_all(&l);
        }
        for (i, e) in l.iter().enumerate() {
            if self.notes && matches!(e.k, K::Match | K::Arm | K::Fails | K::Scrut) {
                let pattern =
                    |e: &&Ev| matches!(e.k, K::Test | K::Bind | K::Alts | K::Alt | K::AltEnd | K::Told | K::Nothing);
                self.w.opening.clear();
                let tests = l[i + 1..].iter().take_while(pattern).filter(|e| e.k == K::Test);
                self.w.opening.extend(tests.map(|e| (e.tk, e.node)));
            }
            self.event(i as u32, *e);
            if e.k == K::Guard {
                self.hold(&l, i as u32, e.ty);
            }
        }
        self.leaves(l.last().map_or(0, |e| e.tk), 0, 0, true);
        self.close();
        self.w.done.push(std::mem::take(&mut self.w.gr));
        self.fx.tl.l = l;
    }
    /// Reads it once more, now with the ways of values.
    pub fn read_again(&mut self) {
        let n = self.w.early.len();
        if let Some(gr) = self.w.done.pop() {
            self.w.gr = gr.anew();
        }
        (self.notes, self.w.cur, self.w.dead) = (true, 0, false);
        self.w.frames.clear();
        self.w.exits.clear();
        self.w.fails.clear();
        self.w.cond = Cond::default();
        self.read();
        self.w.early.truncate(n);
    }
    /// Gives back the buffers.
    pub fn end(mut self) {
        if self.w.used {
            self.w.clear();
        }
        self.fx.tl.spare = Some(self.w);
        self.fx.tl.nodes = self.nodes;
        self.fx.tl.clear();
    }
    pub fn gap(&mut self, tk: u32, why: &'static str) {
        self.w.used = true;
        self.w.gaps.push((tk, why));
    }

    // ------------------------------------------------------------ places
    /// The types of all places, now that all is known. `NONE` if one is not.
    fn types(&mut self) {
        for i in 0..self.nodes.len() {
            let x = self.nodes[i];
            // Most are numbers and the like, without a name.
            if x.par == NONE && x.ty.is_prim() && !matches!(x.el, El::Static | El::Frozen(_)) {
                self.nodes[i].way = MINE;
                continue;
            }
            let ty = if x.ty != Ty::NONE {
                self.full(x.ty)
            } else if x.par == NONE {
                Ty::NONE
            } else {
                self.type_in(x)
            };
            self.nodes[i].ty = ty;
            let of = self.about(ty);
            if !self.asks {
                self.asks = self.place_asks(&x, of);
            }
            let way = if x.par == NONE {
                if matches!(x.el, El::Static | El::Frozen(_)) {
                    0
                } else {
                    MINE
                }
            } else {
                self.way(x)
            };
            self.nodes[i].way =
                way | if of & calm::LIVES != 0 { LIVING } else { 0 } | if of & calm::OPEN != 0 { OPENS } else { 0 };
            self.parts |= matches!(x.el, El::At(..) | El::Rest(_));
        }
        for n in &self.fx.tl.brief {
            self.nodes[*n as usize].way |= PASSING;
        }
    }
    /// `Place::way` of `x`. What it is in comes before it.
    fn way(&self, x: Place) -> u8 {
        let (up, was) = (self.ty(x.par), self.nodes[x.par as usize].way & !(LIVING | OPENS));
        let inside = up == Ty::NONE || mods(up) != 0;
        let owned = match x.el {
            El::Deref => !inside,
            El::Field(f) => {
                if inside {
                    return was;
                }
                let Some(a) = (if f & PART == 0 { self.g.adt(up) } else { None }) else {
                    return was;
                };
                return (was
                    | if !a.is_enum() && a.repr & crate::attr::UNION != 0 {
                        UNION
                    } else {
                        0
                    })
                    & if a.drop.is_some() { !MINE } else { !0 };
            }
            El::At(..) | El::Rest(_) | El::Tail(_) => !inside && matches!(self.g.itself(up), Some(Tk::Array(..))),
            _ => false,
        };
        (if owned { was } else { was & !MINE }) & if x.el == El::Deref { !UNION } else { !0 }
    }
    pub fn full(&self, t: Ty) -> Ty {
        if t.is_row() || t == Ty::NONE {
            return t;
        }
        let t = self.fx.norm(t, true);
        if t.is_local() {
            Ty::NONE
        } else {
            t
        }
    }
    /// The type of a place that was not said, by that of the one it is in.
    fn type_in(&mut self, x: Place) -> Ty {
        let up = self.ty(x.par);
        if up == Ty::NONE {
            return Ty::NONE;
        }
        if x.el == El::Deref {
            return self.inner(up).unwrap_or(Ty::NONE);
        }
        if mods(up) != 0 {
            return Ty::NONE;
        }
        match (x.el, self.g.tys[up]) {
            (El::Index | El::At(..), Tk::Array(t, _) | Tk::Slice(t)) => t,
            (El::Tail(_), _) => up,
            (El::Rest(i), Tk::Array(t, _)) => {
                let (a, b) = self.fx.tl.ranges[i as usize];
                self.g.intern(Tk::Array(t, Len::of(b - a)))
            }
            (El::Field(f), Tk::Tuple(..)) => self.g.tuple_of(up).get((f & !PART) as usize).copied().unwrap_or(Ty::NONE),
            (El::Field(f), Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)) if f & PART == 0 => self.field_ty(up, f),
            _ => Ty::NONE,
        }
    }
    fn field_ty(&mut self, ty: Ty, f: u32) -> Ty {
        let t = self.g.fields[f as usize].ty;
        let app = matches!(self.g.itself(ty), Some(Tk::App(..)));
        let r = if !app {
            self.fx.plain_ty(t)
        } else if self.g.canon(ty) && !self.g.plain(ty) {
            self.fx.nz(t)
        } else {
            let gv = self.fx.app_args(ty);
            self.fx.inst(t, gv)
        };
        self.full(r)
    }
    pub fn ty(&self, n: u32) -> Ty {
        self.nodes[n as usize].ty
    }
    /// What `*` on this type leads to, if that is no call.
    fn inner(&self, ty: Ty) -> Option<Ty> {
        if mods(ty) != 0 {
            return Some(self.g.deref(ty).1);
        }
        self.g.is_box(ty).then(|| self.g.boxed(ty))
    }
    pub fn pointer(&self, ty: Ty) -> bool {
        ty != Ty::NONE && mods(ty) != 0
    }
    pub(super) fn moves(&mut self, n: u32) -> bool {
        self.fx.moves_out(self.nodes[n as usize].ty)
    }

    // ------------------------------------------------------------ the graph
    fn label(&mut self) -> u32 {
        self.w.gr.blocks.push(Block { start: 0, end: 0, seen: false });
        self.w.gr.blocks.len() as u32 - 1
    }
    pub(super) fn parts(&self) -> bool {
        self.parts
    }
    fn close(&mut self) {
        let n = self.w.gr.sts.len() as u32;
        let b = &mut self.w.gr.blocks[self.w.cur as usize];
        if b.end == NONE {
            b.end = n;
        }
    }
    /// A way from `b` to `l`.
    fn edge(&mut self, b: u32, l: u32) {
        self.w.gr.edges.push((b, l));
        self.w.gr.blocks[l as usize].seen = true;
    }
    /// From here to `l`, and not on.
    fn jump(&mut self, l: u32) {
        if !std::mem::replace(&mut self.w.dead, true) {
            self.edge(self.w.cur, l);
        }
    }
    /// The block `l` begins; what comes before does not go on to it by itself.
    fn start(&mut self, l: u32) {
        self.close();
        let n = self.w.gr.sts.len() as u32;
        let b = &mut self.w.gr.blocks[l as usize];
        (b.start, b.end) = (n, NONE);
        (self.w.cur, self.w.dead) = (l, !b.seen);
        self.w.gr.order.push(l);
    }
    fn join(&mut self, l: u32) {
        self.jump(l);
        self.start(l);
    }
    /// Another block follows, which is only reached from here.
    fn next(&mut self) {
        if self.w.dead {
            return;
        }
        let n = self.label();
        self.join(n);
    }
    /// Another block follows, which is only reached from these.
    fn next_from(&mut self, l: &[u32]) {
        let n = self.label();
        for b in l {
            self.edge(*b, n);
        }
        self.start(n);
    }
    /// Finds `Work::ends` and `Work::dead_at`.
    fn ends_of_all(&mut self, l: &[Ev]) {
        self.w.ends.clear();
        self.w.dead_at.clear();
        if self.fx.tl.brief.is_empty() {
            return;
        }
        for (i, e) in l.iter().enumerate().filter(|(_, e)| e.k == K::Dead) {
            if e.x == 0 {
                self.w.dead_at.push((e.node, e.ty, i as u32));
            } else {
                for n in &self.fx.tl.brief[e.node as usize..e.ty as usize] {
                    // What a condition keeps ends with the branch behind it, and for the other ways once more.
                    self.w.ends.entry(*n).or_insert(i as u32);
                }
            }
        }
    }
    /// Does the value `n` without a name end before the variable `var` on a way that leaves both? The order is that of
    /// the ways that go on, and the trail has it also where nothing does: such a value ends with its statement, but in
    /// the last expression of a block before edition 2024 only with what is around the block.
    fn ends_before(&self, n: u32, var: u32) -> bool {
        let dead = self.w.dead_at.iter().find(|x| (x.0..x.1).contains(&var));
        // A parameter outlives all of them.
        let Some(&(.., dead)) = dead else { return true };
        self.w.ends.get(&n).is_some_and(|end| *end < dead)
    }
    /// The way from here leaves the block in which the variables from number `n` on are; `all`: the fn.
    fn leaves(&mut self, tk: u32, n: usize, brief: usize, all: bool) {
        if !self.notes {
            return;
        }
        // The last one that began ends first, also between variables and values without a name.
        let mut left: Vec<(u32, u32)> = self.w.brief[brief.min(self.w.brief.len())..]
            .iter()
            .map(|b| (b.node, b.after))
            .collect();
        for i in (n..self.w.scope.len()).rev() {
            let x = self.w.scope[i];
            for j in (0..left.len()).rev() {
                let (node, after) = left[j];
                if after as usize > i && self.ends_before(node, x) {
                    left.remove(j);
                    self.push(tk, Do::Dead, node);
                }
            }
            if (all || !self.fx.tl.kept.contains(&x)) && !self.fx.tl.forever.contains(&x) {
                self.push(tk, Do::Dead, x);
            }
        }
        for (node, _) in left.into_iter().rev() {
            self.push(tk, Do::Dead, node);
        }
        if all && self.w.gr.keeps {
            self.captured_end(tk);
        }
    }
    /// What it has captured ends with a body that `keeps` it.
    fn captured_end(&mut self, tk: u32) {
        let mut l: Vec<u32> = vec![];
        for x in self.w.gr.sts.iter().filter(|x| matches!(x.what, Do::Ref | Do::Mut)) {
            let root = &self.nodes[self.nodes[x.node as usize].root as usize];
            if matches!(root.el, El::Var(_)) && root.own < self.w.gr.id && !l.contains(&x.node) {
                l.push(x.node);
            }
        }
        for n in l {
            let n = self.captured(n, true, false);
            self.push(tk, Do::Dead, n);
        }
    }
    /// The place `n` is in a value: one that ends with its statement?
    fn begins(&mut self, n: u32) {
        let x = self.root(n);
        if self.nodes[x as usize].way & PASSING != 0 && !self.w.brief.iter().any(|b| b.node == x) {
            self.w.brief.push(Brief { node: x, after: self.w.scope.len() as u32 });
        }
    }
    /// The values number `from` to `to` of `Trail::brief` end, the last one first.
    fn brief_ends(&mut self, tk: u32, from: u32, to: u32) {
        for i in (from..to).rev() {
            let x = self.fx.tl.brief[i as usize];
            self.w.brief.retain(|b| b.node != x);
            self.push(tk, Do::Dead, x);
        }
    }
    fn push(&mut self, tk: u32, what: Do, node: u32) {
        if self.notes
            && matches!(what, Do::Let | Do::Live)
            && self.nodes[node as usize].par == NONE
            && self.nodes[node as usize].way & PASSING == 0
            && !self.w.scope.contains(&node)
        {
            self.w.scope.push(node);
        }
        if !self.w.dead {
            self.w.gr.sts.push(St { tk, what, node, clo: false, two: false });
        }
    }
    /// If `n` is in a union, that: what moves out of a field, or is put there, counts for all of it.
    pub(super) fn union_of(&self, n: u32) -> u32 {
        let (mut i, mut r) = (n, n);
        loop {
            let x = &self.nodes[i as usize];
            if x.par == NONE || x.el == El::Deref {
                return r;
            }
            let ty = self.ty(x.par);
            if matches!(x.el, El::Field(f) if f & PART == 0)
                && ty != Ty::NONE
                && mods(ty) == 0
                && self.g.adt(ty).is_some_and(|a| !a.is_enum() && a.repr & crate::attr::UNION != 0)
            {
                r = x.par;
            }
            i = x.par;
        }
    }
    /// What stands before the first own `Deref` or `Index` on the way to `n`: that is borrowed for it. And does what
    /// that leads to hold a raw pointer that is followed? To find that nothing changes.
    pub(super) fn lent(&self, n: u32) -> (u32, bool) {
        let (mut i, mut raw, mut read) = (n, false, false);
        while self.nodes[i as usize].over {
            let x = &self.nodes[i as usize];
            match x.el {
                El::Over => read = raw,
                El::Deref => {
                    let t = self.ty(x.par);
                    raw |= self.pointer(t) && self.g.deref(t).0 > MUTREF;
                }
                _ => {}
            }
            i = x.par;
        }
        (i, read)
    }
    /// The place `n` is used.
    fn act(&mut self, tk: u32, what: Do, n: u32) {
        if self.w.dead {
            return;
        }
        let n = if self.nodes[n as usize].way & UNION != 0 {
            self.union_of(n)
        } else {
            n
        };
        if what == Do::Move && self.nodes[n as usize].way & MINE == 0 {
            if let Some(m) = self.cannot_move(n) {
                self.w.early.push((tk, m));
            }
        }
        if !self.w.guard.is_empty() {
            if let Some(m) = self.in_guard(what, n) {
                self.w.early.push((tk, m));
            }
        }
        if self.parts {
            self.elements(tk, n);
        }
        let (what, n) = if !self.nodes[n as usize].over {
            (what, n)
        } else {
            let (base, read) = self.lent(n);
            let changes = matches!(what, Do::Mut | Do::Set) && !read;
            (if changes { Do::Mut } else { Do::Ref }, base)
        };
        self.against_guard(tk, what, n);
        self.push(tk, what, n);
    }
    /// What the patterns of each `match` with a guard look at: all of its arms, not only those before a guard. Once for
    /// all, as a `match` may have thousands of guards.
    fn looked_at(&self, l: &[Ev]) -> HashMap<u32, Vec<u32>> {
        let mut r: HashMap<u32, Vec<u32>> = HashMap::default();
        for e in l.iter().filter(|e| e.k == K::Guard) {
            r.entry(e.ty).or_default();
        }
        let mut seen = HashSet::default();
        for h in &self.fx.tl.heads {
            let Some(of) = r.get_mut(&h.0) else { continue };
            for e in &l[h.1 as usize..h.2 as usize] {
                if e.k == K::Test
                    && (!self.nothing_read(e.node) || self.pointer_before(e.node))
                    && seen.insert((h.0, e.node))
                {
                    of.push(e.node);
                }
            }
        }
        r
    }
    /// What the arm of the guard at event `at`, of the `match` that is event `of`, binds by value.
    fn bound_by_arm(&self, l: &[Ev], of: u32, at: u32) -> Vec<u32> {
        // They are in the order of their ends, and its own pattern is right before it.
        let heads = &self.fx.tl.heads;
        let before = &heads[..heads.partition_point(|h| h.2 <= at)];
        let own = before.iter().rev().find(|h| h.0 == of);
        let events = own.map_or(&[][..], |h| &l[h.1 as usize..h.2 as usize]);
        let bound = events.iter().filter(|e| e.k == K::Bind && e.x & !OF_PARAM == 0);
        bound.map(|e| e.ty).collect()
    }
    /// The guard with the pointers `n` of `Trail::holds` begins or succeeds.
    fn note_hold(&mut self, tk: u32, i: u32, n: u32) {
        if self.notes && !self.fx.tl.holds[n as usize].is_empty() {
            self.push(tk, Do::Note, i);
        }
    }
    fn pointer_before(&self, n: u32) -> bool {
        self.nodes[n as usize].el == El::Deref
    }
    /// The guard at event `at` of `l` begins: what it must leave alone. The arms before and after it look at the same
    /// places, so what it changes would make them wrong.
    fn hold(&mut self, l: &[Ev], at: u32, of: u32) {
        self.w.guards.push((self.w.outs.len(), self.w.held.len(), of));
        for n in self.bound_by_arm(l, of, at) {
            let mut r = std::mem::take(&mut self.w.held);
            self.held_for(n, Held::Lent, &mut r);
            self.w.held = r;
        }
    }
    /// The place `n` and the pointers on the way there.
    fn held_for(&self, n: u32, how: Held, to: &mut Vec<(u32, Held)>) {
        if self.nodes[n as usize].over {
            return to.push((self.lent(n).0, Held::Lent));
        }
        to.push((n, how));
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            if x.el == El::Deref {
                to.push((x.par, Held::Looked));
            }
            i = x.par;
        }
    }
    /// While a guard is read there are pointers to all that the arms look at and to what the arm binds by value, as in
    /// rustc: what the matched value borrows is lent until it succeeds.
    fn fill_holds(&mut self) {
        let l = std::mem::take(&mut self.fx.tl.l);
        let mut looked = self.looked_at(&l);
        let mut shared = HashMap::<u32, Vec<(u32, u32)>>::default();
        self.w.looked.clear();
        for (of, l) in &looked {
            let mut r = vec![];
            l.iter().for_each(|n| self.held_for(*n, Held::Looked, &mut r));
            let mut seen = HashSet::default();
            r.retain(|x| seen.insert(*x));
            self.w.looked.insert(*of, r);
        }
        let mut own = vec![0];
        for (at, e) in l.iter().enumerate() {
            match e.k {
                K::Closure => own.push(e.node),
                K::ClosureEnd => {
                    own.pop();
                }
                _ => {}
            }
            if e.k != K::Guard {
                continue;
            }
            let own = own.last().copied().unwrap_or(0);
            // Those to what all arms look at are the same for each guard.
            let mut r = match looked.remove(&e.ty) {
                Some(l) => {
                    let r = self.pointers_to(l, own);
                    shared.insert(e.ty, r.clone());
                    r
                }
                None => shared[&e.ty].clone(),
            };
            let bound = self.bound_by_arm(&l, e.ty, at as u32);
            r.extend(self.pointers_to(bound, own));
            self.fx.tl.holds[e.node as usize] = r;
        }
        self.fx.tl.l = l;
    }
    /// New pointers to those of the places `l` for which it matters, in the closure `own`: each with its place.
    fn pointers_to(&mut self, l: Vec<u32>, own: u32) -> Vec<(u32, u32)> {
        let mut r = vec![];
        for n in l {
            let ty = self.ty(n);
            if ty == Ty::NONE || !(self.behind_pointer(n) || self.living(n)) {
                continue;
            }
            let ty = self.fx.ptr_to(ty, REF);
            let i = self.nodes.len() as u32;
            self.nodes.push(Place {
                par: NONE,
                el: El::Temp,
                ty,
                root: i,
                child: NONE,
                next: NONE,
                own,
                over: false,
                lent: false,
                way: MINE | LIVING,
            });
            r.push((i, n));
        }
        r
    }
    /// Does the way to `n` lead through a reference?
    fn behind_pointer(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            if self.nodes[n as usize].el == El::Deref && self.pointer(self.ty(self.nodes[n as usize].par)) {
                return true;
            }
            n = self.nodes[n as usize].par;
        }
        false
    }
    /// Is something done to the place `n` that the guard around it must not do?
    fn against_guard(&mut self, tk: u32, what: Do, n: u32) {
        // What a closure does counts where it is made.
        let closures = self.w.outs.len();
        let Some(first) = self.w.guards.iter().position(|g| g.0 == closures) else {
            return;
        };
        let x = St { tk, what, node: n, clo: false, two: false };
        let Some(way) = self.way_of(&x) else { return };
        if !matches!(what, Do::Set | Do::Mut) && !way.against(false) {
            return;
        }
        let looked = self.w.guards[first..].iter().filter_map(|g| self.w.looked.get(&g.2)).flatten();
        for &(of, how) in looked.chain(&self.w.held[self.w.guards[first].1..]) {
            let wrong = match how {
                // Of a place in it the arms have not asked.
                Held::Looked => matches!(what, Do::Set | Do::Mut) && (n == of || !self.is_in(n, of)),
                Held::Lent => way.against(false),
            };
            if !wrong || !self.meets(of, n, way.depth()) {
                continue;
            }
            let name = self.name_of(n);
            let msg = match (how, what) {
                (Held::Looked, Do::Set) => format!("cannot assign `{name}` in match guard"),
                (Held::Looked, _) => format!("cannot mutably borrow `{name}` in match guard"),
                _ => self.conflict_of(false, n, way),
            };
            self.w.early.push((tk, msg));
            return;
        }
    }
    /// One element by an index is all of the array to rustc, if a pattern may have moved some.
    fn elements(&mut self, tk: u32, n: u32) {
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            if x.el == El::Index {
                self.push(tk, Do::Look, x.par);
            }
            i = self.nodes[i as usize].par;
        }
    }
    fn take(&mut self, tk: u32, n: u32) {
        let what = if self.moves(n) { Do::Move } else { Do::Copy };
        self.act(tk, what, n);
    }
    fn again(&mut self, n: u32) -> bool {
        let mut met = self.w.met;
        let r = self.notes && self.met(&mut met, n);
        self.w.met = met;
        r
    }
    /// A pattern looks at a place. All tests come before anything moves, also those of other alternatives.
    fn test(&mut self, tk: u32, n: u32) {
        // The alternatives look at the same places again.
        if self.w.tested.contains(&n) {
            return;
        }
        let (l, from) = (self.w.gr.sts.len(), self.w.arm);
        self.act(tk, Do::Look, n);
        if self.w.gr.sts.len() == l || from > l {
            return;
        }
        self.w.gr.sts[from..].rotate_right(1);
        self.w.arm += 1;
        self.w.tested.push(n);
        // The blocks since then begin one later.
        let (first, cur) = (self.w.first as usize, self.w.cur as usize);
        if first == cur {
            return;
        }
        for (i, b) in self.w.gr.blocks.iter_mut().enumerate().skip(first) {
            if i != first {
                b.start += 1;
            }
            if b.end != NONE {
                b.end += 1;
            }
        }
    }

    /// All that the next pattern tests is read before the ways part where it matches and where not: a borrow that is in
    /// use on either conflicts with that. `known` was read already. Gives the places.
    fn look_ahead(&mut self, known: Option<u32>) -> Vec<u32> {
        let mut looked = vec![];
        if self.w.dead {
            return looked;
        }
        for (tk, n) in std::mem::take(&mut self.w.opening) {
            // What an own `Deref` leads to is asked for once, by the pattern.
            if !self.nodes[n as usize].over && Some(n) != known && !looked.contains(&n) {
                self.act(tk, Do::Look, n);
                looked.push(n);
            }
        }
        looked
    }

    // ------------------------------------------------------------ ways
    /// A branching: the first way goes on from the blocks `go`, the others from `from`.
    fn enter(&mut self, go: Vec<u32>, from: Vec<u32>) {
        let end = self.label();
        self.w.frames.push(Frame { end, from, ..Default::default() });
        self.next_from(&go);
        self.pattern();
    }
    /// The condition that ends before event `i`.
    fn ways(&mut self, i: u32) -> Cond {
        if self.w.cond.at == i && i != 0 {
            return std::mem::take(&mut self.w.cond);
        }
        let l = if self.w.dead { vec![] } else { vec![self.w.cur] };
        Cond { yes: l.clone(), no: l, at: i }
    }
    fn logic(&mut self, i: u32, and: bool) {
        let c = self.ways(i);
        let (go, out) = if and { (c.yes, c.no) } else { (c.no, c.yes) };
        self.w.logic.push((and, out));
        self.next_from(&go);
    }
    fn logic_end(&mut self, i: u32) {
        let mut c = self.ways(i);
        let Some((and, out)) = self.w.logic.pop() else { return };
        if and {
            c.no.extend(out);
        } else {
            c.yes.extend(out);
        }
        for l in [&mut c.yes, &mut c.no] {
            self.gather(l);
        }
        let mut all: Vec<u32> = c.yes.iter().chain(&c.no).copied().collect();
        all.sort();
        all.dedup();
        self.next_from(&all);
        c.at = i + 1;
        self.w.cond = c;
    }
    /// Many ways that go on to the same places meet in a block of their own first.
    fn gather(&mut self, l: &mut Vec<u32>) {
        if l.len() < 5 {
            return;
        }
        l.sort();
        l.dedup();
        let n = self.label();
        for b in l.drain(..) {
            self.edge(b, n);
        }
        // It has no statements, and comes before what follows.
        let at = self.w.gr.sts.len() as u32;
        let b = &mut self.w.gr.blocks[n as usize];
        (b.start, b.end) = (at, at);
        self.w.gr.order.push(n);
        l.push(n);
    }
    /// A pattern begins, or what it has bound is known.
    fn pattern(&mut self) {
        (self.w.arm, self.w.first) = (self.w.gr.sts.len(), self.w.cur);
        self.w.tested.clear();
        self.w.tested.extend(self.w.frames.last().and_then(|f| f.looked));
        self.w.bound.clear();
    }
    /// The blocks from which the condition that ends with event `i`, which is `e`, holds, and from which it fails.
    fn ends(&mut self, i: u32, e: Ev) -> (Vec<u32>, Vec<u32>) {
        let mut c = self.ways(i);
        if e.x != 0 {
            c.no.clear();
        }
        while self.w.fails.last().is_some_and(|x| x.0 >= e.ty) {
            c.no.extend(self.w.fails.pop().unwrap().1);
        }
        (c.yes, c.no)
    }
    fn event(&mut self, i: u32, e: Ev) {
        let (tk, n) = (e.tk, e.node);
        match e.k {
            K::Use => {
                self.take(tk, n);
                // Behind an own `Deref` that is a use of what this is called on. The copy is noted, too.
                if self.notes && self.nodes[n as usize].over && self.nodes[n as usize].way & LIVING != 0 {
                    self.push(tk, Do::Note, i);
                }
            }
            K::Look => self.act(tk, Do::Copy, n),
            K::Test => {
                if !self.again(n) {
                    self.test(tk, n);
                }
            }
            K::Ref => self.act(tk, Do::Ref, n),
            K::Mut => {
                self.act(tk, Do::Mut, n);
                if e.x != 0 {
                    if let Some(x) = self.w.gr.sts.last_mut() {
                        x.two = x.what == Do::Mut;
                    }
                }
            }
            K::Set => {
                self.act(tk, Do::Set, n);
                // Between the drop of the old value and the new one there is none: the solver wants a place for that.
                // But a new value names the lifetimes of a closure in its type, too.
                if self.notes
                    && self.nodes[n as usize].par == NONE
                    && self.drop_uses(n)
                    && (self.nodes[n as usize].way & LIVING != 0 || !self.g.hasc(self.ty(n)))
                {
                    self.push(tk, Do::Note, i);
                }
            }
            K::Change => {
                self.act(tk, Do::Copy, n);
                self.act(tk, Do::Set, n);
            }
            K::Param => {
                if !self.w.outs.is_empty() {
                    self.push(tk, Do::Let, n);
                }
            }
            K::Let => self.push(tk, Do::Let, n),
            K::Unset => self.push(tk, Do::Live, n),
            K::Bind => {
                self.bind(e);
                if self.notes {
                    self.push(tk, Do::Note, i);
                }
            }
            K::Scrut => {
                let el = self.nodes[self.nodes[n as usize].root as usize].el;
                self.w.met = NONE;
                if el == El::Value {
                    self.push(tk, Do::Let, self.nodes[n as usize].root);
                    if self.notes {
                        self.begins(n);
                    }
                }
                let looked = self.look_ahead(None);
                self.w.before = self.w.cur;
                self.next();
                self.pattern();
                self.w.tested.extend(looked);
            }
            K::Ends => {
                let t = self.full(Ty::of_bits(e.ty));
                if t != Ty::NONE && self.fx.valueless(t) {
                    if !self.w.dead {
                        self.w.gr.lost.push(self.w.cur);
                    }
                    self.w.dead = true;
                }
            }
            K::Stop => {
                if e.x != 0 {
                    self.leaves(tk, 0, 0, true);
                }
                self.w.dead = true;
            }
            K::Dead if e.x != 0 => {
                // Behind a condition it is on both ways.
                let cond = self.w.cond.at == i && i != 0;
                if !self.notes {
                    self.w.cond.at += cond as u32;
                    return;
                }
                if !cond {
                    return self.brief_ends(tk, n, e.ty);
                }
                let c = self.ways(i);
                let [yes, no] = [&c.yes, &c.no].map(|l| {
                    self.next_from(l);
                    self.brief_ends(tk, n, e.ty);
                    if self.w.dead {
                        vec![]
                    } else {
                        vec![self.w.cur]
                    }
                });
                self.w.cond = Cond { yes, no, at: i + 1 };
            }
            K::Dead => {
                if self.notes {
                    let i = self.w.scope.partition_point(|x| *x < n);
                    self.leaves(tk, i, self.w.brief.len(), false);
                    self.w.scope.truncate(i);
                }
            }
            K::Fails => {
                let looked = self.look_ahead(None);
                let c = self.ways(i);
                self.w.fails.push((i, c.no));
                self.next_from(&c.yes);
                self.pattern();
                self.w.tested.extend(looked);
            }
            K::Logic => self.logic(i, e.x == 2),
            K::LogicEnd => self.logic_end(i),
            K::Not => {
                if self.w.cond.at == i {
                    std::mem::swap(&mut self.w.cond.yes, &mut self.w.cond.no);
                    self.w.cond.at += 1;
                }
            }
            K::If => {
                let (yes, no) = self.ends(i, e);
                self.enter(yes, no);
            }
            K::Match => {
                let l = if self.w.dead { vec![] } else { vec![self.w.cur] };
                let looked = self.look_ahead(None);
                self.enter(l.clone(), l);
                self.w.frames.last_mut().unwrap().looked = looked.first().copied();
                self.w.tested.extend(looked);
            }
            K::While => {
                let Some(&c) = self.w.exits.last() else {
                    return self.gap(tk, "a condition of no loop");
                };
                let end = self.w.frames[c].end;
                self.w.frames[c].left = true;
                let (yes, no) = self.ends(i, e);
                for b in no {
                    self.edge(b, end);
                }
                self.next_from(&yes);
            }
            K::Else => {
                // The pattern matched: that goes on behind the `else`.
                let end = self.label();
                self.jump(end);
                self.next_from(&[self.w.before]);
                self.w.frames.push(Frame { end, ..Default::default() });
            }
            K::Arm => {
                let Some(f) = self.w.frames.last_mut() else {
                    return self.gap(tk, "an arm of nothing");
                };
                let (end, mut from) = (f.end, std::mem::take(&mut f.from));
                self.gather(&mut from);
                self.jump(end);
                self.next_from(&from);
                let known = self.w.frames.last().and_then(|f| f.looked);
                let looked = self.look_ahead(known);
                if !looked.is_empty() {
                    from = vec![self.w.cur];
                    self.next();
                }
                self.w.frames.last_mut().unwrap().from = from;
                self.pattern();
                self.w.tested.extend(looked);
            }
            K::Join => self.leave(tk),
            K::Exit => {
                self.w.exits.pop();
                self.leave(tk);
            }
            // With a guard: each alternative begins where the one before it, and all before that, have failed.
            K::Alts if e.x != 0 => {
                let end = self.label();
                self.w.alts.push((NONE, end));
            }
            K::Alt if e.x != 0 => {
                let (Some(&(_, end)), Some(f)) = (self.w.alts.last(), self.w.frames.last()) else {
                    return self.gap(tk, "an alternative of nothing");
                };
                let from = f.from.clone();
                self.jump(end);
                self.next_from(&from);
                self.pattern();
            }
            K::Alts => {
                self.next();
                let end = self.label();
                self.w.alts.push((if self.w.dead { NONE } else { self.w.cur }, end));
                self.next();
            }
            K::Alt => {
                let Some(&(from, end)) = self.w.alts.last() else {
                    return self.gap(tk, "an alternative of nothing");
                };
                self.jump(end);
                if from != NONE {
                    self.next_from(&[from]);
                }
            }
            K::AltEnd => {
                if let Some((_, end)) = self.w.alts.pop() {
                    self.join(end);
                }
            }
            K::Guard => {
                self.w.guard_briefs.push(self.w.brief.len());
                self.guard();
                self.note_hold(tk, i, n);
            }
            K::GuardEnd => {
                self.w.guard.clear();
                if let Some((_, from, _)) = self.w.guards.pop() {
                    self.w.held.truncate(from);
                }
                let (yes, mut no) = self.ends(i, e);
                // What an `if let` in it keeps ends with the arm, or where the guard fails.
                let from = self.w.guard_briefs.pop().unwrap_or(0);
                if self.notes && self.w.brief.len() > from && !no.is_empty() {
                    self.next_from(&no);
                    for j in (from..self.w.brief.len()).rev() {
                        self.push(tk, Do::Dead, self.w.brief[j].node);
                    }
                    no = vec![self.w.cur];
                }
                // A guard may have moved what the arms test: they look again.
                if let Some(f) = self.w.frames.last_mut() {
                    f.from.extend(no);
                    f.looked = None;
                }
                self.next_from(&yes);
                self.note_hold(tk, i, n);
                self.move_now();
            }
            K::Block => {
                let end = self.label();
                self.w.exits.push(self.w.frames.len());
                self.w.frames.push(Frame {
                    end,
                    vars: self.w.scope.len(),
                    brief: self.w.brief.len(),
                    ..Default::default()
                });
            }
            K::Loop => {
                let (head, end) = (self.label(), self.label());
                self.join(head);
                self.next();
                self.w.exits.push(self.w.frames.len());
                self.w.frames.push(Frame {
                    end,
                    head,
                    vars: self.w.scope.len(),
                    brief: self.w.brief.len(),
                    ..Default::default()
                });
            }
            K::Back => {
                self.w.exits.pop();
                let Some(f) = self.w.frames.pop() else {
                    return self.gap(tk, "the end of no loop");
                };
                self.jump(f.head);
                if e.x == 0 && !self.w.gr.edges.iter().any(|x| x.1 == f.end) {
                    self.w.gr.lost.push(f.head);
                }
                if e.x != 0 && !f.left && self.w.gr.blocks[f.head as usize].seen {
                    self.edge(f.head, f.end);
                }
                self.start(f.end);
            }
            K::Break | K::Continue => {
                let Some(f) = self.w.exits.get(n as usize).map(|c| &self.w.frames[*c]) else {
                    return self.gap(tk, "leaves no loop that is known");
                };
                let (f, vars, brief) = (if e.k == K::Break { f.end } else { f.head }, f.vars, f.brief);
                self.leaves(tk, vars, if e.x != 0 { self.w.brief.len() } else { brief }, false);
                self.jump(f);
            }
            K::May => {
                let Some(f) = self.w.exits.get(n as usize).map(|c| self.w.frames[*c].end) else {
                    return self.gap(tk, "leaves no loop that is known");
                };
                if self.w.dead {
                    return;
                }
                self.edge(self.w.cur, f);
                self.next();
            }
            K::Closure => {
                let gr = std::mem::replace(&mut self.w.gr, Graph::new(n, e.x));
                let is_async = self.g.tok(tk) == kw(s::ASYNC) && self.g.tok(tk + 2).kind() == k::LC;
                self.w.gr.keeps = self.w.gr.mv && (is_async || self.fx.tl.once.contains(&n));
                self.w.outs.push(Out {
                    gr,
                    cur: std::mem::take(&mut self.w.cur),
                    dead: std::mem::take(&mut self.w.dead),
                    frames: std::mem::take(&mut self.w.frames),
                    exits: std::mem::take(&mut self.w.exits),
                    scope: std::mem::take(&mut self.w.scope),
                    brief: std::mem::take(&mut self.w.brief),
                    tk,
                });
            }
            K::ClosureEnd => {
                let Some(o) = self.w.outs.pop() else {
                    return self.gap(tk, "the end of no closure");
                };
                self.close();
                let mut gr = std::mem::replace(&mut self.w.gr, o.gr);
                (self.w.cur, self.w.dead, self.w.frames, self.w.exits, self.w.scope, self.w.brief) =
                    (o.cur, o.dead, o.frames, o.exits, o.scope, o.brief);
                self.capture(&mut gr, o.tk);
                self.w.done.push(gr);
                if self.notes {
                    self.push(tk, Do::Note, i);
                }
            }
            K::Give | K::Lend | K::Call | K::Told | K::Item => {
                if self.notes {
                    match e.k {
                        K::Lend => self.begins(e.ty),
                        K::Give if n != NONE => self.begins(n),
                        _ => {}
                    }
                    self.push(tk, Do::Note, i);
                }
            }
            K::Nothing => {}
        }
    }
    fn leave(&mut self, tk: u32) {
        let Some(f) = self.w.frames.pop() else {
            return self.gap(tk, "arms without a branching");
        };
        self.join(f.end);
    }
    /// What the pattern moves it moves after the guard.
    fn guard(&mut self) {
        self.w.guard = self.w.bound.clone();
        self.w.kept.clear();
        let from = self.w.arm;
        if !self.w.gr.sts[from..].iter().any(|x| x.what == Do::Move) {
            return;
        }
        self.close();
        // How many of the statements before each one go.
        let (mut gone, mut n) = (vec![], 0);
        for x in &self.w.gr.sts[from..] {
            gone.push(n);
            n += (x.what == Do::Move) as u32;
        }
        gone.push(n);
        let first = self.w.first;
        for i in first..self.w.gr.blocks.len() as u32 {
            let b = &mut self.w.gr.blocks[i as usize];
            if b.end == NONE || b.end <= from as u32 {
                continue;
            }
            let (a, z) = (b.start.max(from as u32), b.end);
            self.w.kept.extend(
                self.w.gr.sts[a as usize..z as usize]
                    .iter()
                    .filter(|x| x.what == Do::Move)
                    .map(|x| (i, *x)),
            );
            if b.start >= from as u32 {
                b.start -= gone[b.start as usize - from];
            }
            b.end -= gone[z as usize - from];
        }
        let mut i = 0;
        self.w.gr.sts.retain(|x| {
            i += 1;
            i <= from || x.what != Do::Move
        });
        self.w.gr.blocks[self.w.cur as usize].end = NONE;
        self.w.shape.clear();
        if self.w.cur != first {
            self.w
                .shape
                .extend(self.w.gr.edges.iter().filter(|e| e.0 >= first && e.1 > first));
        }
        self.w.last = self.w.cur;
    }
    /// After the guard: what the pattern moves, for each alternative in its own way.
    fn move_now(&mut self) {
        let kept = std::mem::take(&mut self.w.kept);
        if kept.is_empty() || self.w.dead {
            return;
        }
        if self.w.shape.is_empty() {
            for (_, x) in kept {
                self.push(x.tk, x.what, x.node);
            }
            return;
        }
        let mut l: Vec<u32> = self.w.shape.iter().map(|e| e.1).filter(|b| *b != self.w.last).collect();
        l.sort();
        l.dedup();
        l.push(self.w.last);
        let new: Vec<u32> = l.iter().map(|_| self.label()).collect();
        let cur = self.w.cur;
        let of = |b: u32| l.iter().position(|x| *x == b).map_or(cur, |i| new[i]);
        for &(a, b) in &std::mem::take(&mut self.w.shape) {
            self.edge(of(a), of(b));
        }
        let first = self.w.first;
        for (_, x) in kept.iter().filter(|x| x.0 == first) {
            self.push(x.tk, x.what, x.node);
        }
        for (i, b) in l.iter().enumerate() {
            self.start(new[i]);
            for (_, x) in kept.iter().filter(|x| x.0 == *b) {
                self.push(x.tk, x.what, x.node);
            }
        }
    }
    fn bind(&mut self, e: Ev) {
        let (n, from) = (e.node, e.ty);
        self.w.bound.push(n);
        match (e.x & !OF_PARAM) as u32 {
            _ if self.again(from) => {}
            REF => self.act(e.tk, Do::Ref, from),
            MUTREF => self.act(e.tk, Do::Mut, from),
            _ => self.take(e.tk, from),
        }
        let El::Var(tk) = self.nodes[n as usize].el else { return };
        // What is done to a parameter of a fn is told from what is done to other variables by this.
        if e.x & OF_PARAM == 0 || !self.w.outs.is_empty() {
            self.push(tk, Do::Let, n);
        }
    }

    // ------------------------------------------------------------ closures
    /// What the closure with graph `gr` captures is used where it stands, at `tk`: rustc's rules since 2021.
    fn capture(&mut self, gr: &mut Graph, tk: u32) {
        let whole = self.g.edition_of(tk) < "2021";
        // Place, and how: 0 by reference, 1 by one to change it, 2 by value.
        let mut l: Vec<(u32, u8)> = vec![];
        let mut at = Buckets::default();
        for x in &gr.sts {
            if matches!(x.what, Do::Note | Do::Dead) || x.what == Do::Look && self.nothing_read(x.node) {
                continue;
            }
            let root = &self.nodes[self.nodes[x.node as usize].root as usize];
            if !matches!(root.el, El::Var(_)) || root.own >= gr.id {
                continue;
            }
            let how = match x.what {
                Do::Let | Do::Live => continue,
                _ if gr.mv || gr.asy && root.own == self.w.gr.id => 2,
                Do::Move => 2,
                Do::Mut | Do::Set if !self.behind_raw(x.node) => 1,
                _ => 0,
            };
            let n = self.captured(x.node, how == 2, whole);
            if how == 1 && self.frozen(x.node).is_some_and(|w| w != n && self.is_in(w, n)) {
                gr.behind.push(x.node);
            }
            match at.find((n, 0), |i| l[i].0 == n) {
                Some(i) => l[i].1 = l[i].1.max(how),
                None => {
                    l.push((n, how));
                    at.push((n, 0));
                }
            }
        }
        let all = l.clone();
        // A place within another one that is captured goes with that.
        let around = |s: &Self, n: u32| {
            let mut up = s.nodes[n as usize].par;
            while up != NONE && at.find((up, 0), |i| all[i].0 == up).is_none() {
                up = s.nodes[up as usize].par;
            }
            up
        };
        for &(n, how) in &all {
            let up = around(self, n);
            if up != NONE {
                let i = at.find((up, 0), |i| all[i].0 == up).unwrap();
                l[i].1 = l[i].1.max(how);
            }
        }
        for (n, how) in l {
            if self.w.dead || around(self, n) != NONE {
                continue;
            }
            let what = match how {
                0 => Do::Ref,
                1 => Do::Mut,
                _ => {
                    if self.moves(n) {
                        Do::Move
                    } else {
                        Do::Copy
                    }
                }
            };
            // A change behind a `&` is an error where the closure is, not in it.
            if what == Do::Mut && self.nodes[self.nodes[n as usize].root as usize].own >= self.w.gr.id {
                if let Some(why) = self.frozen(n).filter(|x| self.nodes[*x as usize].el == El::Deref) {
                    let mut top = n;
                    while self.nodes[top as usize].el != El::Deref {
                        top = self.nodes[top as usize].par;
                    }
                    let m = format!(
                        "cannot borrow `{}` as mutable, as it is behind {}",
                        self.name_of(top),
                        self.behind(why)
                    );
                    self.w.early.push((tk, m));
                }
            }
            self.against_guard(tk, what, n);
            self.w.gr.sts.push(St { tk, what, node: n, clo: true, two: false });
        }
    }
    pub(super) fn is_in(&self, mut n: u32, up: u32) -> bool {
        while n != up && n != NONE {
            n = self.nodes[n as usize].par;
        }
        n != NONE
    }
    /// Does the way to `n` lead through a raw pointer? That is only read by whoever changes the place.
    pub(super) fn behind_raw(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let (x, up) = (&self.nodes[n as usize], self.ty(self.nodes[n as usize].par));
            if x.el == El::Deref && up != Ty::NONE && mods(up) != 0 && self.g.deref(up).0 > MUTREF {
                return true;
            }
            n = x.par;
        }
        false
    }
    /// As much of the way to `n` as a closure captures.
    pub(super) fn captured(&mut self, n: u32, value: bool, whole: bool) -> u32 {
        let mut way = vec![n];
        while self.nodes[*way.last().unwrap() as usize].par != NONE {
            way.push(self.nodes[*way.last().unwrap() as usize].par);
        }
        way.reverse();
        if whole {
            return way[0];
        }
        // Nothing moves out of what has a `Drop`; it can be copied from there.
        let moves = value && self.moves(n);
        for w in way.windows(2) {
            let (up, x) = (&self.nodes[w[0] as usize], &self.nodes[w[1] as usize]);
            let ends = match x.el {
                El::Deref => value || self.pointer(up.ty) && self.g.deref(up.ty).0 > MUTREF,
                El::Field(f) if f & PART == 0 && up.ty != Ty::NONE && mods(up.ty) == 0 => {
                    self.g.adt(up.ty).is_some_and(|a| {
                        a.is_enum() && a.nvariants > 1
                            || a.repr & crate::attr::UNION != 0
                            || a.drop.is_some() && moves
                            || a.repr & crate::attr::PACKED != 0
                    })
                }
                El::Field(_) => false,
                _ => true,
            };
            if ends {
                return w[0];
            }
        }
        n
    }
}
