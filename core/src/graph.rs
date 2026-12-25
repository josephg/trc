//! From the trail of a body (`trail.rs`) to a graph of blocks, as rustc's MIR is one, whose statements use, move, borrow or set places.
//! `borrowck.rs` checks it.
use super::{trail::*, *};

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
    /// The body of an `async move` block: what it captures ends with it.
    pub keeps: bool,
    /// The body of an `async` closure: it takes the parameters of that, and borrows the rest.
    pub asy: bool,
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
            if b.start < a.end || b.start == a.end && b.end <= b.start { l.push((b.start, a.end + 1)); }
        }
    }
    /// The graph of a body, in the memory of the one before.
    fn anew(mut self) -> Self {
        self.sts.clear();
        self.blocks.clear();
        self.edges.clear();
        self.order.clear();
        self.behind.clear();
        (self.id, self.mv, self.asy, self.keeps) = (0, false, false, false);
        self.blocks.push(Block { start: 0, end: NONE, seen: true });
        self.order.push(0);
        self
    }
}
/// Memory that the next body uses again.
#[derive(Default)]
pub struct Spare {
    gr: Graph,
    done: Vec<Graph>,
    frames: Vec<Frame>,
    bound: Vec<u32>,
    pub flow: Flows,
    pub look: loans::Look,
    ways: straight::Ways,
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
    /// How many variables there were in `Maker::scope`.
    vars: usize,
    /// What the first arm of a `match` tests was looked at before the ways part, once for all arms.
    looked: Option<u32>,
}
/// A condition was read up to the event `at`: the blocks from which it goes on if it holds, and if not.
#[derive(Default)]
struct Cond {
    yes: Vec<u32>,
    no: Vec<u32>,
    at: u32,
}
/// What is outside of a closure while that is read.
struct Out {
    gr: Graph,
    cur: u32,
    dead: bool,
    frames: Vec<Frame>,
    exits: Vec<usize>,
    scope: Vec<u32>,
    brief: Vec<u32>,
    tk: u32,
}

pub struct Maker<'a, 'g> {
    pub fx: &'a mut Fx<'g>,
    pub g: &'g G,
    pub nodes: Vec<Place>,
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
    /// What the first arm of the `match` that begins now tests, and where.
    opening: Option<(u32, u32)>,
    /// What the pattern of an arm has bound while its guard is read.
    pub guard: Vec<u32>,
    pub done: Vec<Graph>,
    pub flow: Flows,
    pub look: loans::Look,
    /// What `regions.rs` found, for who asks next.
    pub lives: Option<regions::Lives>,
    /// Does a pattern name elements of an array?
    parts: bool,
    /// Does a place ask for `'static`?
    pub asks: bool,
    /// Errors that depend on nothing that comes before them: where and what.
    pub early: Vec<(u32, String)>,
    /// What `straight.rs` works with.
    pub ways: straight::Ways,
    /// What is not understood: no error of this body counts.
    pub gaps: Vec<(u32, &'static str)>,
    /// How many associated types are being looked up, one in another.
    pub deep: u32,
    /// Are the ways of values written too, and the ends of variables?
    pub notes: bool,
    /// While a closure is looked at: `Maker::kept_by`.
    pub inner: Option<(u32, Vec<u32>)>,
    /// See `Maker::met`.
    met: u32,
    /// With `notes`: the variables that there are now.
    scope: Vec<u32>,
    /// The same of `Trail::brief`.
    brief: Vec<u32>,
}

impl<'a, 'g> Maker<'a, 'g> {
    pub fn new(fx: &'a mut Fx<'g>) -> Self {
        let (nodes, g) = (std::mem::take(&mut fx.tl.nodes), fx.g);
        let s = std::mem::take(&mut fx.tl.spare);
        let mut m = Maker { fx, g, nodes, gr: s.gr.anew(), cur: 0, dead: false, frames: s.frames, exits: vec![], outs: vec![], cond: Cond::default(), logic: vec![], alts: vec![], fails: vec![], before: 0, arm: 0, first: 0, last: 0, kept: vec![], shape: vec![], bound: s.bound, tested: vec![], opening: None, guard: vec![], done: s.done, flow: s.flow, look: s.look, ways: s.ways, parts: false, asks: false, early: vec![], gaps: vec![], deep: 0, notes: false, inner: None, met: NONE, scope: vec![], brief: vec![], lives: None };
        m.types();
        m.notes = m.fx.tl.clos != 0;
        m
    }
    /// Reads the whole trail.
    pub fn read(&mut self) {
        let l = std::mem::take(&mut self.fx.tl.l);
        self.scope.clear();
        self.brief.clear();
        if self.notes { for i in 0..self.fx.tl.params.len() { let n = self.root(self.fx.tl.params[i].1); self.scope.push(n); } }
        for (i, e) in l.iter().enumerate() {
            if e.k == K::Match && self.notes { self.opening = l[i + 1..].iter().find(|e| !matches!(e.k, K::Alts | K::Alt)).filter(|e| e.k == K::Test).map(|e| (e.tk, e.node)); }
            self.event(i as u32, *e);
        }
        self.leaves(l.last().map_or(0, |e| e.tk), 0, true);
        self.close();
        self.done.push(std::mem::take(&mut self.gr));
        self.fx.tl.l = l;
    }
    /// Reads it once more, now with the ways of values.
    pub fn read_again(&mut self) {
        let n = self.early.len();
        if let Some(gr) = self.done.pop() { self.gr = gr.anew(); }
        (self.notes, self.cur, self.dead) = (true, 0, false);
        self.frames.clear();
        self.exits.clear();
        self.fails.clear();
        self.cond = Cond::default();
        self.read();
        self.early.truncate(n);
    }
    /// Gives back the buffers.
    pub fn end(mut self) {
        self.frames.clear();
        let gr = self.done.pop().unwrap_or_default();
        self.done.clear();
        self.fx.tl.spare = Spare { gr, done: self.done, frames: self.frames, bound: self.bound, flow: self.flow, look: self.look, ways: self.ways };
        self.fx.tl.nodes = self.nodes;
        self.fx.tl.clear();
    }
    pub fn gap(&mut self, tk: u32, why: &'static str) { self.gaps.push((tk, why)); }

    // ------------------------------------------------------------ places
    /// The types of all places, now that all is known. `NONE` if one is not.
    fn types(&mut self) {
        for i in 0..self.nodes.len() {
            let x = self.nodes[i];
            let ty = if x.ty != NONE { self.full(x.ty) } else if x.par == NONE { NONE } else { self.type_in(x) };
            self.nodes[i].ty = ty;
            let of = self.about(ty);
            if !self.asks { self.asks = self.place_asks(&x, of); }
            let way = if x.par == NONE { if matches!(x.el, El::Static | El::Frozen(_)) { 0 } else { MINE } } else { self.way(x) };
            self.nodes[i].way = way | if of & calm::LIVES != 0 { LIVING } else { 0 } | if of & calm::OPEN != 0 { OPENS } else { 0 };
            self.parts |= matches!(x.el, El::At(_) | El::Rest(_));
        }
        for n in &self.fx.tl.brief { self.nodes[*n as usize].way |= PASSING; }
    }
    /// `Place::way` of `x`. What it is in comes before it.
    fn way(&self, x: Place) -> u8 {
        let (up, was) = (self.ty(x.par), self.nodes[x.par as usize].way & !(LIVING | OPENS));
        let inside = up == NONE || mods(up) != 0;
        let owned = match x.el {
            El::Deref => !inside,
            El::Field(f) => {
                if inside { return was; }
                let Some(a) = (if f & PART == 0 { self.g.adt(up) } else { None }) else { return was };
                return (was | if a.kind != 3 && a.repr & crate::attr::UNION != 0 { UNION } else { 0 }) & if a.drop != 0 { !MINE } else { !0 };
            }
            El::At(_) | El::Rest(_) | El::Tail(_) => !inside && matches!(self.g.tys[up as usize], Tk::Array(..)),
            _ => false,
        };
        (if owned { was } else { was & !MINE }) & if x.el == El::Deref { !UNION } else { !0 }
    }
    pub fn full(&self, t: Ty) -> Ty {
        if t < LOCAL || t == NONE { return t; }
        let t = self.fx.norm(t, true);
        if t & LOCAL != 0 { NONE } else { t }
    }
    /// The type of a place that was not said, by that of the one it is in.
    fn type_in(&mut self, x: Place) -> Ty {
        let up = self.ty(x.par);
        if up == NONE { return NONE; }
        if x.el == El::Deref { return self.inner(up).unwrap_or(NONE); }
        if mods(up) != 0 { return NONE; }
        match (x.el, self.g.tys[up as usize]) {
            (El::Index | El::At(_), Tk::Array(t, _) | Tk::Slice(t)) => t,
            (El::Tail(_), _) => up,
            (El::Rest(i), Tk::Array(t, _)) => { let (a, b) = self.fx.tl.ranges[i as usize]; self.g.intern(Tk::Array(t, b - a)) }
            (El::Field(f), Tk::Tuple(..)) => self.g.tuple_of(up).get((f & !PART) as usize).copied().unwrap_or(NONE),
            (El::Field(f), Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)) if f & PART == 0 => self.field_ty(up, f),
            _ => NONE,
        }
    }
    fn field_ty(&mut self, ty: Ty, f: u32) -> Ty {
        let t = self.g.fields[f as usize].ty;
        let app = matches!(self.g.tys[ty as usize], Tk::App(..));
        let r = if !app { self.fx.plain_ty(t) } else if self.g.canon(ty) && !self.g.plain(ty) { self.fx.nz(t) } else {
            let gv = self.fx.app_args(ty);
            self.fx.inst(t, gv)
        };
        self.full(r)
    }
    pub fn ty(&self, n: u32) -> Ty { self.nodes[n as usize].ty }
    /// What `*` on this type leads to, if that is no call.
    fn inner(&self, ty: Ty) -> Option<Ty> {
        if mods(ty) != 0 { return Some(self.g.deref(ty).1); }
        self.g.is_box(ty).then(|| self.g.boxed(ty))
    }
    pub fn pointer(&self, ty: Ty) -> bool { ty != NONE && mods(ty) != 0 }
    pub(super) fn moves(&mut self, n: u32) -> bool { self.fx.moves_out(self.nodes[n as usize].ty) }

    // ------------------------------------------------------------ the graph
    fn label(&mut self) -> u32 {
        self.gr.blocks.push(Block { start: 0, end: 0, seen: false });
        self.gr.blocks.len() as u32 - 1
    }
    pub(super) fn parts(&self) -> bool { self.parts }
    fn close(&mut self) {
        let n = self.gr.sts.len() as u32;
        let b = &mut self.gr.blocks[self.cur as usize];
        if b.end == NONE { b.end = n; }
    }
    /// A way from `b` to `l`.
    fn edge(&mut self, b: u32, l: u32) {
        self.gr.edges.push((b, l));
        self.gr.blocks[l as usize].seen = true;
    }
    /// From here to `l`, and not on.
    fn jump(&mut self, l: u32) { if !std::mem::replace(&mut self.dead, true) { self.edge(self.cur, l); } }
    /// The block `l` begins; what comes before does not go on to it by itself.
    fn start(&mut self, l: u32) {
        self.close();
        let n = self.gr.sts.len() as u32;
        let b = &mut self.gr.blocks[l as usize];
        (b.start, b.end) = (n, NONE);
        (self.cur, self.dead) = (l, !b.seen);
        self.gr.order.push(l);
    }
    fn join(&mut self, l: u32) {
        self.jump(l);
        self.start(l);
    }
    /// Another block follows, which is only reached from here.
    fn next(&mut self) {
        if self.dead { return; }
        let n = self.label();
        self.join(n);
    }
    /// Another block follows, which is only reached from these.
    fn next_from(&mut self, l: &[u32]) {
        let n = self.label();
        for b in l { self.edge(*b, n); }
        self.start(n);
    }
    /// The way from here leaves the block in which the variables from number `n` on are; `all`: the fn.
    fn leaves(&mut self, tk: u32, n: usize, all: bool) {
        if !self.notes { return; }
        if all { for i in (0..self.brief.len()).rev() { let x = self.brief[i]; self.push(tk, Do::Dead, x); } }
        for i in (n..self.scope.len()).rev() { let x = self.scope[i]; if (all || !self.fx.tl.kept.contains(&x)) && !self.fx.tl.forever.contains(&x) { self.push(tk, Do::Dead, x); } }
        if all && self.gr.keeps { self.captured_end(tk); }
    }
    /// What an `async move` block has captured ends with it.
    fn captured_end(&mut self, tk: u32) {
        let mut l: Vec<u32> = vec![];
        for x in self.gr.sts.iter().filter(|x| matches!(x.what, Do::Ref | Do::Mut)) {
            let root = &self.nodes[self.nodes[x.node as usize].root as usize];
            if matches!(root.el, El::Var(_)) && root.own < self.gr.id && !l.contains(&x.node) { l.push(x.node); }
        }
        for n in l {
            let n = self.captured(n, true, false);
            self.push(tk, Do::Dead, n);
        }
    }
    /// The place `n` is in a value: one that ends with its statement?
    fn begins(&mut self, n: u32) {
        let x = self.root(n);
        if self.nodes[x as usize].way & PASSING != 0 && !self.brief.contains(&x) { self.brief.push(x); }
    }
    /// The values number `from` to `to` of `Trail::brief` end, the last one first.
    fn brief_ends(&mut self, tk: u32, from: u32, to: u32) {
        for i in (from..to).rev() {
            let x = self.fx.tl.brief[i as usize];
            self.brief.retain(|y| *y != x);
            self.push(tk, Do::Dead, x);
        }
    }
    fn push(&mut self, tk: u32, what: Do, node: u32) {
        if self.notes && matches!(what, Do::Let | Do::Live) && self.nodes[node as usize].par == NONE && self.nodes[node as usize].way & PASSING == 0 && !self.scope.contains(&node) { self.scope.push(node); }
        if !self.dead { self.gr.sts.push(St { tk, what, node, clo: false, two: false }); }
    }
    /// If `n` is in a union, that: what moves out of a field, or is put there, counts for all of it.
    pub(super) fn union_of(&self, n: u32) -> u32 {
        let (mut i, mut r) = (n, n);
        loop {
            let x = &self.nodes[i as usize];
            if x.par == NONE || x.el == El::Deref { return r; }
            let ty = self.ty(x.par);
            if matches!(x.el, El::Field(f) if f & PART == 0) && ty != NONE && mods(ty) == 0 && self.g.adt(ty).is_some_and(|a| a.kind != 3 && a.repr & crate::attr::UNION != 0) { r = x.par; }
            i = x.par;
        }
    }
    /// What stands before the first own `Deref` or `Index` on the way to `n`: that is borrowed for it. And does what that leads to hold a raw
    /// pointer that is followed? To find that nothing changes.
    pub(super) fn lent(&self, n: u32) -> (u32, bool) {
        let (mut i, mut raw, mut read) = (n, false, false);
        while self.nodes[i as usize].over {
            let x = &self.nodes[i as usize];
            match x.el {
                El::Over => read = raw,
                El::Deref => { let t = self.ty(x.par); raw |= self.pointer(t) && self.g.deref(t).0 > MUTREF; }
                _ => {}
            }
            i = x.par;
        }
        (i, read)
    }
    /// The place `n` is used.
    fn act(&mut self, tk: u32, what: Do, n: u32) {
        if self.dead { return; }
        let n = if self.nodes[n as usize].way & UNION != 0 { self.union_of(n) } else { n };
        if what == Do::Move && self.nodes[n as usize].way & MINE == 0 { if let Some(m) = self.cannot_move(n) { self.early.push((tk, m)); } }
        if !self.guard.is_empty() { if let Some(m) = self.in_guard(what, n) { self.early.push((tk, m)); } }
        if self.parts { self.elements(tk, n); }
        if !self.nodes[n as usize].over { return self.push(tk, what, n); }
        let (base, read) = self.lent(n);
        self.push(tk, if matches!(what, Do::Mut | Do::Set) && !read { Do::Mut } else { Do::Ref }, base);
    }
    /// One element by an index is all of the array to rustc, if a pattern may have moved some.
    fn elements(&mut self, tk: u32, n: u32) {
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            if x.el == El::Index { self.push(tk, Do::Look, x.par); }
            i = self.nodes[i as usize].par;
        }
    }
    fn take(&mut self, tk: u32, n: u32) {
        let what = if self.moves(n) { Do::Move } else { Do::Copy };
        self.act(tk, what, n);
    }
    fn again(&mut self, n: u32) -> bool {
        let mut met = self.met;
        let r = self.notes && self.met(&mut met, n);
        self.met = met;
        r
    }
    /// A pattern looks at a place. All tests come before anything moves, also those of other alternatives.
    fn test(&mut self, tk: u32, n: u32) {
        // The alternatives look at the same places again.
        if self.tested.contains(&n) { return; }
        let (l, from) = (self.gr.sts.len(), self.arm);
        self.act(tk, Do::Look, n);
        if self.gr.sts.len() == l || from > l { return; }
        self.gr.sts[from..].rotate_right(1);
        self.arm += 1;
        if self.tested.len() == 8 { self.tested.remove(0); }
        self.tested.push(n);
        // The blocks since then begin one later.
        let (first, cur) = (self.first as usize, self.cur as usize);
        if first == cur { return; }
        for (i, b) in self.gr.blocks.iter_mut().enumerate().skip(first) {
            if i != first { b.start += 1; }
            if b.end != NONE { b.end += 1; }
        }
    }

    // ------------------------------------------------------------ ways
    /// A branching: the first way goes on from the blocks `go`, the others from `from`.
    fn enter(&mut self, go: Vec<u32>, from: Vec<u32>) {
        let end = self.label();
        self.frames.push(Frame { end, from, ..Default::default() });
        self.next_from(&go);
        self.pattern();
    }
    /// The condition that ends before event `i`.
    fn ways(&mut self, i: u32) -> Cond {
        if self.cond.at == i && i != 0 { return std::mem::take(&mut self.cond); }
        let l = if self.dead { vec![] } else { vec![self.cur] };
        Cond { yes: l.clone(), no: l, at: i }
    }
    fn logic(&mut self, i: u32, and: bool) {
        let c = self.ways(i);
        let (go, out) = if and { (c.yes, c.no) } else { (c.no, c.yes) };
        self.logic.push((and, out));
        self.next_from(&go);
    }
    fn logic_end(&mut self, i: u32) {
        let mut c = self.ways(i);
        let Some((and, out)) = self.logic.pop() else { return };
        if and { c.no.extend(out); } else { c.yes.extend(out); }
        for l in [&mut c.yes, &mut c.no] { self.gather(l); }
        let mut all: Vec<u32> = c.yes.iter().chain(&c.no).copied().collect();
        all.sort();
        all.dedup();
        self.next_from(&all);
        c.at = i + 1;
        self.cond = c;
    }
    /// Many ways that go on to the same places meet in a block of their own first.
    fn gather(&mut self, l: &mut Vec<u32>) {
        if l.len() < 5 { return; }
        l.sort();
        l.dedup();
        let n = self.label();
        for b in l.drain(..) { self.edge(b, n); }
        // It has no statements, and comes before what follows.
        let at = self.gr.sts.len() as u32;
        let b = &mut self.gr.blocks[n as usize];
        (b.start, b.end) = (at, at);
        self.gr.order.push(n);
        l.push(n);
    }
    /// A pattern begins, or what it has bound is known.
    fn pattern(&mut self) {
        (self.arm, self.first) = (self.gr.sts.len(), self.cur);
        self.tested.clear();
        self.tested.extend(self.frames.last().and_then(|f| f.looked));
        self.bound.clear();
    }
    /// The blocks from which the condition that ends with event `i`, which is `e`, holds, and from which it fails.
    fn ends(&mut self, i: u32, e: Ev) -> (Vec<u32>, Vec<u32>) {
        let mut c = self.ways(i);
        if e.x != 0 { c.no.clear(); }
        while self.fails.last().is_some_and(|x| x.0 >= e.ty) { c.no.extend(self.fails.pop().unwrap().1); }
        (c.yes, c.no)
    }
    fn event(&mut self, i: u32, e: Ev) {
        let (tk, n) = (e.tk, e.node);
        match e.k {
            K::Use => self.take(tk, n),
            K::Look => self.act(tk, Do::Copy, n),
            K::Test => if !self.again(n) { self.test(tk, n); },
            K::Ref => self.act(tk, Do::Ref, n),
            K::Mut => {
                self.act(tk, Do::Mut, n);
                if e.x != 0 { if let Some(x) = self.gr.sts.last_mut() { x.two = x.what == Do::Mut; } }
            }
            K::Set => {
                self.act(tk, Do::Set, n);
                // Between the drop of the old value and the new one there is none: the solver wants a place for that.
                if self.notes && self.nodes[n as usize].par == NONE && self.drop_uses(n) { self.push(tk, Do::Note, i); }
            }
            K::Change => {
                self.act(tk, Do::Copy, n);
                self.act(tk, Do::Set, n);
            }
            K::Param => if !self.outs.is_empty() { self.push(tk, Do::Let, n); },
            K::Let => self.push(tk, Do::Let, n),
            K::Unset => self.push(tk, Do::Live, n),
            K::Bind => {
                self.bind(e);
                if self.notes { self.push(tk, Do::Note, i); }
            }
            K::Scrut => {
                let el = self.nodes[self.nodes[n as usize].root as usize].el;
                self.met = NONE;
                if el == El::Value { self.push(tk, Do::Let, self.nodes[n as usize].root); if self.notes { self.begins(n); } }
                self.before = self.cur;
                self.next();
                self.pattern();
            }
            K::Ends => {
                let t = self.full(e.ty);
                if t != NONE && self.fx.valueless(t) { self.dead = true; }
            }
            K::Stop => {
                if e.x != 0 { self.leaves(tk, 0, true); }
                self.dead = true;
            }
            K::Dead if e.x != 0 => {
                // Behind a condition it is on both ways.
                let cond = self.cond.at == i && i != 0;
                if !self.notes { self.cond.at += cond as u32; return; }
                if !cond { return self.brief_ends(tk, n, e.ty); }
                let c = self.ways(i);
                let [yes, no] = [&c.yes, &c.no].map(|l| {
                    self.next_from(l);
                    self.brief_ends(tk, n, e.ty);
                    if self.dead { vec![] } else { vec![self.cur] }
                });
                self.cond = Cond { yes, no, at: i + 1 };
            }
            K::Dead => if self.notes {
                let i = self.scope.partition_point(|x| *x < n);
                self.leaves(tk, i, false);
                self.scope.truncate(i);
            },
            K::Fails => {
                let c = self.ways(i);
                self.fails.push((i, c.no));
                self.next_from(&c.yes);
                self.pattern();
            }
            K::Logic => self.logic(i, e.x == 2),
            K::LogicEnd => self.logic_end(i),
            K::Not => if self.cond.at == i {
                std::mem::swap(&mut self.cond.yes, &mut self.cond.no);
                self.cond.at += 1;
            },
            K::If => {
                let (yes, no) = self.ends(i, e);
                self.enter(yes, no);
            }
            K::Match => {
                let l = if self.dead { vec![] } else { vec![self.cur] };
                let first = self.opening.take().filter(|x| !self.dead && !self.nodes[x.1 as usize].over);
                if let Some((tk, n)) = first { self.act(tk, Do::Look, n); }
                let looked = first.map(|x| x.1);
                self.enter(l.clone(), l);
                self.frames.last_mut().unwrap().looked = looked;
                self.tested.extend(looked);
            }
            K::While => {
                let Some(&c) = self.exits.last() else { return self.gap(tk, "a condition of no loop") };
                let end = self.frames[c].end;
                self.frames[c].left = true;
                let (yes, no) = self.ends(i, e);
                for b in no { self.edge(b, end); }
                self.next_from(&yes);
            }
            K::Else => {
                // The pattern matched: that goes on behind the `else`.
                let end = self.label();
                self.jump(end);
                self.next_from(&[self.before]);
                self.frames.push(Frame { end, ..Default::default() });
            }
            K::Arm => {
                let Some(f) = self.frames.last_mut() else { return self.gap(tk, "an arm of nothing") };
                let (end, mut from) = (f.end, std::mem::take(&mut f.from));
                self.gather(&mut from);
                self.jump(end);
                self.next_from(&from);
                self.frames.last_mut().unwrap().from = from;
                self.pattern();
            }
            K::Join => self.leave(tk),
            K::Exit => {
                self.exits.pop();
                self.leave(tk);
            }
            // With a guard: each alternative begins where the one before it, and all before that, have failed.
            K::Alts if e.x != 0 => {
                let end = self.label();
                self.alts.push((NONE, end));
            }
            K::Alt if e.x != 0 => {
                let (Some(&(_, end)), Some(f)) = (self.alts.last(), self.frames.last()) else { return self.gap(tk, "an alternative of nothing") };
                let from = f.from.clone();
                self.jump(end);
                self.next_from(&from);
                self.pattern();
            }
            K::Alts => {
                self.next();
                let end = self.label();
                self.alts.push((if self.dead { NONE } else { self.cur }, end));
                self.next();
            }
            K::Alt => {
                let Some(&(from, end)) = self.alts.last() else { return self.gap(tk, "an alternative of nothing") };
                self.jump(end);
                if from != NONE { self.next_from(&[from]); }
            }
            K::AltEnd => if let Some((_, end)) = self.alts.pop() { self.join(end); },
            K::Guard => self.guard(),
            K::GuardEnd => {
                self.guard.clear();
                let (yes, no) = self.ends(i, e);
                // A guard may have moved what the arms test: they look again.
                if let Some(f) = self.frames.last_mut() { f.from.extend(no); f.looked = None; }
                self.next_from(&yes);
                self.move_now();
            }
            K::Block => {
                let end = self.label();
                self.exits.push(self.frames.len());
                self.frames.push(Frame { end, vars: self.scope.len(), ..Default::default() });
            }
            K::Loop => {
                let (head, end) = (self.label(), self.label());
                self.join(head);
                self.next();
                self.exits.push(self.frames.len());
                self.frames.push(Frame { end, head, vars: self.scope.len(), ..Default::default() });
            }
            K::Back => {
                self.exits.pop();
                let Some(f) = self.frames.pop() else { return self.gap(tk, "the end of no loop") };
                self.jump(f.head);
                if e.x != 0 && !f.left && self.gr.blocks[f.head as usize].seen { self.edge(f.head, f.end); }
                self.start(f.end);
            }
            K::Break | K::Continue => {
                let Some(f) = self.exits.get(n as usize).map(|c| &self.frames[*c]) else { return self.gap(tk, "leaves no loop that is known") };
                let (f, vars) = (if e.k == K::Break { f.end } else { f.head }, f.vars);
                self.leaves(tk, vars, false);
                self.jump(f);
            }
            K::May => {
                let Some(f) = self.exits.get(n as usize).map(|c| self.frames[*c].end) else { return self.gap(tk, "leaves no loop that is known") };
                if self.dead { return; }
                self.edge(self.cur, f);
                self.next();
            }
            K::Closure => {
                let gr = std::mem::replace(&mut self.gr, Graph::new(n, e.x));
                self.gr.keeps = self.gr.mv && self.g.tok(tk) == kw(s::ASYNC) && self.g.tok(tk + 2) & 63 == k::LC;
                self.outs.push(Out { gr, cur: std::mem::take(&mut self.cur), dead: std::mem::take(&mut self.dead), frames: std::mem::take(&mut self.frames), exits: std::mem::take(&mut self.exits), scope: std::mem::take(&mut self.scope), brief: std::mem::take(&mut self.brief), tk });
            }
            K::ClosureEnd => {
                let Some(o) = self.outs.pop() else { return self.gap(tk, "the end of no closure") };
                self.close();
                let mut gr = std::mem::replace(&mut self.gr, o.gr);
                (self.cur, self.dead, self.frames, self.exits, self.scope, self.brief) = (o.cur, o.dead, o.frames, o.exits, o.scope, o.brief);
                self.capture(&mut gr, o.tk);
                self.done.push(gr);
                if self.notes { self.push(tk, Do::Note, i); }
            }
            K::Give | K::Lend | K::Call | K::Told | K::Item => if self.notes {
                if e.k == K::Lend { self.begins(e.ty); }
                self.push(tk, Do::Note, i);
            },
            K::Nothing => {}
        }
    }
    fn leave(&mut self, tk: u32) {
        let Some(f) = self.frames.pop() else { return self.gap(tk, "arms without a branching") };
        self.join(f.end);
    }
    /// What the pattern moves it moves after the guard.
    fn guard(&mut self) {
        self.guard = self.bound.clone();
        self.kept.clear();
        let from = self.arm;
        if !self.gr.sts[from..].iter().any(|x| x.what == Do::Move) { return; }
        self.close();
        // How many of the statements before each one go.
        let (mut gone, mut n) = (vec![], 0);
        for x in &self.gr.sts[from..] {
            gone.push(n);
            n += (x.what == Do::Move) as u32;
        }
        gone.push(n);
        let first = self.first;
        for i in first..self.gr.blocks.len() as u32 {
            let b = &mut self.gr.blocks[i as usize];
            if b.end == NONE || b.end <= from as u32 { continue; }
            let (a, z) = (b.start.max(from as u32), b.end);
            self.kept.extend(self.gr.sts[a as usize..z as usize].iter().filter(|x| x.what == Do::Move).map(|x| (i, *x)));
            if b.start >= from as u32 { b.start -= gone[b.start as usize - from]; }
            b.end -= gone[z as usize - from];
        }
        let mut i = 0;
        self.gr.sts.retain(|x| { i += 1; i <= from || x.what != Do::Move });
        self.gr.blocks[self.cur as usize].end = NONE;
        self.shape.clear();
        if self.cur != first { self.shape.extend(self.gr.edges.iter().filter(|e| e.0 >= first && e.1 > first)); }
        self.last = self.cur;
    }
    /// After the guard: what the pattern moves, for each alternative in its own way.
    fn move_now(&mut self) {
        let kept = std::mem::take(&mut self.kept);
        if kept.is_empty() || self.dead { return; }
        if self.shape.is_empty() {
            for (_, x) in kept { self.push(x.tk, x.what, x.node); }
            return;
        }
        let mut l: Vec<u32> = self.shape.iter().map(|e| e.1).filter(|b| *b != self.last).collect();
        l.sort();
        l.dedup();
        l.push(self.last);
        let new: Vec<u32> = l.iter().map(|_| self.label()).collect();
        let cur = self.cur;
        let of = |b: u32| l.iter().position(|x| *x == b).map_or(cur, |i| new[i]);
        for &(a, b) in &std::mem::take(&mut self.shape) { self.edge(of(a), of(b)); }
        let first = self.first;
        for (_, x) in kept.iter().filter(|x| x.0 == first) { self.push(x.tk, x.what, x.node); }
        for (i, b) in l.iter().enumerate() {
            self.start(new[i]);
            for (_, x) in kept.iter().filter(|x| x.0 == *b) { self.push(x.tk, x.what, x.node); }
        }
    }
    fn bind(&mut self, e: Ev) {
        let (n, from) = (e.node, e.ty);
        self.bound.push(n);
        match (e.x & !OF_PARAM) as u32 {
            _ if self.again(from) => {}
            REF => self.act(e.tk, Do::Ref, from),
            MUTREF => self.act(e.tk, Do::Mut, from),
            _ => self.take(e.tk, from),
        }
        let El::Var(tk) = self.nodes[n as usize].el else { return };
        // What is done to a parameter of a fn is told from what is done to other variables by this.
        if e.x & OF_PARAM == 0 || !self.outs.is_empty() { self.push(tk, Do::Let, n); }
    }

    // ------------------------------------------------------------ closures
    /// What the closure with graph `gr` captures is used where it stands, at `tk`: rustc's rules since 2021.
    fn capture(&mut self, gr: &mut Graph, tk: u32) {
        let whole = self.g.edition_of(tk) < "2021";
        // Place, and how: 0 by reference, 1 by one to change it, 2 by value.
        let mut l: Vec<(u32, u8)> = vec![];
        for x in &gr.sts {
            if matches!(x.what, Do::Note | Do::Dead) || x.what == Do::Look && self.nothing_read(x.node) { continue; }
            let root = &self.nodes[self.nodes[x.node as usize].root as usize];
            if !matches!(root.el, El::Var(_)) || root.own >= gr.id { continue; }
            let how = match x.what { Do::Let | Do::Live => continue, _ if gr.mv || gr.asy && root.own == self.gr.id => 2, Do::Move => 2, Do::Mut | Do::Set if !self.behind_raw(x.node) => 1, _ => 0 };
            let n = self.captured(x.node, how == 2, whole);
            if how == 1 && self.frozen(x.node).is_some_and(|w| w != n && self.is_in(w, n)) { gr.behind.push(x.node); }
            match l.iter_mut().find(|y| y.0 == n) { Some(y) => y.1 = y.1.max(how), None => l.push((n, how)) }
        }
        let all = l.clone();
        // A place within another one that is captured goes with that.
        let around = |s: &Self, n: u32| {
            let mut up = s.nodes[n as usize].par;
            while up != NONE && !all.iter().any(|y| y.0 == up) { up = s.nodes[up as usize].par; }
            up
        };
        for &(n, how) in &all {
            let up = around(self, n);
            if up != NONE { let y = l.iter_mut().find(|y| y.0 == up).unwrap(); y.1 = y.1.max(how); }
        }
        for (n, how) in l {
            if self.dead || around(self, n) != NONE { continue; }
            let what = match how { 0 => Do::Ref, 1 => Do::Mut, _ => if self.moves(n) { Do::Move } else { Do::Copy } };
            // A change behind a `&` is an error where the closure is, not in it.
            if what == Do::Mut && self.nodes[self.nodes[n as usize].root as usize].own >= self.gr.id {
                if let Some(why) = self.frozen(n).filter(|x| self.nodes[*x as usize].el == El::Deref) {
                    let mut top = n;
                    while self.nodes[top as usize].el != El::Deref { top = self.nodes[top as usize].par; }
                    let m = format!("cannot borrow `{}` as mutable, as it is behind {}", self.name_of(top), self.behind(why));
                    self.early.push((tk, m));
                }
            }
            self.gr.sts.push(St { tk, what, node: n, clo: true, two: false });
        }
    }
    pub(super) fn is_in(&self, mut n: u32, up: u32) -> bool {
        while n != up && n != NONE { n = self.nodes[n as usize].par; }
        n != NONE
    }
    /// Does the way to `n` lead through a raw pointer? That is only read by whoever changes the place.
    pub(super) fn behind_raw(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let (x, up) = (&self.nodes[n as usize], self.ty(self.nodes[n as usize].par));
            if x.el == El::Deref && up != NONE && mods(up) != 0 && self.g.deref(up).0 > MUTREF { return true; }
            n = x.par;
        }
        false
    }
    /// As much of the way to `n` as a closure captures.
    pub(super) fn captured(&mut self, n: u32, value: bool, whole: bool) -> u32 {
        let mut way = vec![n];
        while self.nodes[*way.last().unwrap() as usize].par != NONE { way.push(self.nodes[*way.last().unwrap() as usize].par); }
        way.reverse();
        if whole { return way[0]; }
        // Nothing moves out of what has a `Drop`; it can be copied from there.
        let moves = value && self.moves(n);
        for w in way.windows(2) {
            let (up, x) = (&self.nodes[w[0] as usize], &self.nodes[w[1] as usize]);
            let ends = match x.el {
                El::Deref => value || self.pointer(up.ty) && self.g.deref(up.ty).0 > MUTREF,
                El::Field(f) if f & PART == 0 && up.ty != NONE && mods(up.ty) == 0 => self.g.adt(up.ty).is_some_and(|a| a.kind == 3 && a.nvariants > 1 || a.repr & crate::attr::UNION != 0 || a.drop != 0 && moves || a.repr & crate::attr::PACKED != 0),
                El::Field(_) => false,
                _ => true,
            };
            if ends { return w[0]; }
        }
        n
    }
}
