//! Borrows that something conflicts with. `risky` is a short look at the trail that clears most bodies; for the others
//! a log is written, on which `solve` decides. What conflicts with what is as in `check_access_for_conflict` and
//! places_conflict.rs of rustc 1.100.1.
use super::{calm::*, graph::*, trail::*, *};
use crate::lex::Token;

/// How much of a place something needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Depth {
    /// Not what is behind pointers in it.
    Shallow,
    Deep,
    Drop,
}
/// What an access does to its place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Way {
    /// `Peek`: which variant is it?
    Peek,
    Read,
    Share,
    /// It is borrowed for a change; `Hold`: that begins later, with the call for which it is.
    Lend,
    Hold,
    /// `Replace`: what was there is dropped first.
    Set,
    Replace,
    Move,
    /// It is at its end; `Drop`: and is dropped then.
    Dead,
    Drop,
}
impl Way {
    pub(super) fn depth(self) -> Depth {
        match self {
            Way::Set | Way::Peek | Way::Dead => Depth::Shallow,
            Way::Drop | Way::Replace => Depth::Drop,
            _ => Depth::Deep,
        }
    }
    /// Does it conflict with a borrow of the same memory, which is for a `change`?
    pub(super) fn against(self, change: bool) -> bool {
        change || !matches!(self, Way::Peek | Way::Read | Way::Share | Way::Hold)
    }
}
/// A borrow: the number of its event, the place that is borrowed, for a change?, the place of the pointer. `two`: the
/// change begins later, at `from`.
struct Borrow {
    at: u32,
    /// The place is on the stack, or what drops its variable may change it; and where that ends, if a borrow must not
    /// outlive it.
    own: bool,
    dead: u32,
    of: u32,
    change: bool,
    two: bool,
    to: u32,
    from: u32,
}
/// An access: the number of its event, the place, what it does, the borrow whose change begins with it, and the next
/// one of the same root.
struct Access {
    at: u32,
    of: u32,
    way: Way,
    by: u32,
    next: u32,
}
/// A step through a body.
enum Step<'a> {
    Access(u32, Way),
    Event(&'a Ev),
    Loop,
    Back,
    Dead(u32, u32, bool),
}

/// Memory for the short look, by places.
#[derive(Default)]
pub struct Look {
    /// Per place: those that a borrow may pass between are one tree.
    up: Vec<u32>,
    /// And from one tree to another, where borrows only pass in that direction.
    pub(super) ways: Vec<(u32, u32)>,
    /// Nodes that live for ever; what a call names; what is captured and has no closure yet.
    pub(super) out: Vec<u32>,
    named: Vec<u32>,
    caught: Vec<u32>,
    /// Those of them that it changes.
    changed: Vec<u32>,
    /// For the look at single borrows, see `span`: per root its events in `events`, with the next one; per event
    /// whether its links are known; per node its links.
    of_root: Vec<u32>,
    events: Vec<(u32, u32)>,
    known: Vec<bool>,
    link: Vec<u32>,
    links: Vec<(u32, u32)>,
    ever: Vec<bool>,
    seen: Vec<u32>,
    todo: Vec<u32>,
    steps: u32,
    /// The first and the last event that names one of the tree, or one that its borrows pass to.
    first: Vec<u32>,
    last: Vec<u32>,
    /// Per root its accesses.
    list: Vec<u32>,
    tail: Vec<u32>,
    /// Per root whether something in it is borrowed.
    own: Vec<bool>,
    /// The roots that these three have something for: the rest of them is as it should be at the start.
    used: Vec<u32>,
    /// The variables that the graph names, and per root whether it is one of them. A body with many closures has as
    /// many graphs, which must not all go through all of its places.
    here: Vec<u32>,
    is_here: Vec<bool>,
    /// All events of the body are looked at, those of its closures too.
    whole: bool,
    accesses: Vec<Access>,
    borrows: Vec<Borrow>,
    loops: Vec<(u32, u32)>,
    /// The ends of blocks: event, and which places are in them.
    ends: Vec<(u32, u32, u32, bool)>,
    /// Values without a name and the events where they end, in order.
    briefs: Vec<(u32, u32)>,
    /// Per tree the last end of a block where a drop uses lifetimes, and the first of these variables: the last one
    /// goes first.
    dropped: Vec<(u32, u32)>,
    /// The borrows that are in danger: their events, in order.
    pub danger: Vec<u32>,
    /// What conflicts with each of them, and until when it is in use: for `-C borrowck=show`.
    pub cause: Vec<(u32, u32)>,
}
impl Look {
    fn find(&mut self, mut n: u32) -> u32 {
        while self.up[n as usize] != n {
            self.up[n as usize] = self.up[self.up[n as usize] as usize];
            n = self.up[n as usize];
        }
        n
    }
    /// Borrows pass between `a` and `b` in both directions.
    fn both(&mut self, a: u32, b: u32) {
        self.ways.extend([(a, b), (b, a)]);
    }
    fn tie(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        self.up[a.max(b) as usize] = a.min(b);
    }
    /// What a tree passes on is in use as long as that where it goes.
    fn pass_on(&mut self) {
        let mut more = !self.ways.is_empty();
        while std::mem::take(&mut more) {
            for i in (0..self.ways.len()).rev() {
                let (a, b) = self.ways[i];
                let (a, b) = (self.find(a) as usize, self.find(b) as usize);
                let (first, last, dropped) = (
                    self.first[a].min(self.first[b]),
                    self.last[a].max(self.last[b]),
                    later(self.dropped[a], self.dropped[b]),
                );
                more |= (first, last, dropped) != (self.first[a], self.last[a], self.dropped[a]);
                (self.first[a], self.last[a], self.dropped[a]) = (first, last, dropped);
            }
        }
    }
    /// Something in the variable `root` is named by event `at`.
    #[inline]
    fn see(&mut self, root: u32, at: u32) {
        self.begins(root, at);
        self.last[root as usize] = at;
    }
    /// The variable `root` is there from event `at` on: what a loop behind that puts in it is there the next time
    /// round.
    #[inline]
    fn begins(&mut self, root: u32, at: u32) {
        let first = &mut self.first[root as usize];
        *first = at.min(*first);
    }
    fn add(&mut self, at: u32, root: u32, of: u32, way: Way, by: u32) {
        let (root, i) = (root as usize, self.accesses.len() as u32);
        self.accesses.push(Access { at, of, way, by, next: NONE });
        if self.tail[root] == NONE {
            self.list[root] = i;
        } else {
            self.accesses[self.tail[root] as usize].next = i;
        }
        self.tail[root] = i;
    }
}
/// Which end of a block is the later one, and which variable goes later in it.
fn later(a: (u32, u32), b: (u32, u32)) -> (u32, u32) {
    if a.0 > b.0 || a.0 == b.0 && a.1 < b.1 {
        a
    } else {
        b
    }
}
/// For ever: the tree of what comes from outside of the body or leaves it.
pub(super) const ALWAYS: u32 = u32::MAX - 1;

impl Maker<'_, '_> {
    pub(super) fn root(&self, n: u32) -> u32 {
        self.nodes[n as usize].root
    }
    fn named(&self, n: u32) -> bool {
        matches!(self.nodes[self.root(n) as usize].el, El::Var(_) | El::Value | El::Temp)
    }
    /// May a borrow of this place be forgotten? Behind a `&` or a raw pointer nothing that is done to the way there
    /// matters (`ignore_borrow`).
    pub(super) fn forgotten(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let x = &self.nodes[n as usize];
            n = x.par;
            if x.el == El::Deref && self.pointer(self.ty(n)) && self.g.deref(self.ty(n)).0 != MUTREF {
                return true;
            }
        }
        !self.named(n)
            || self
                .inner
                .as_ref()
                .is_some_and(|(id, but)| self.nodes[n as usize].own < *id && !but.contains(&n))
    }
    /// Which variables of others the closure `gr` has as its own or for a change. All other ones that it captures are
    /// behind a `&`: that to the closure, or the one by which it captures. So a borrow of these is forgotten in it,
    /// though a raw pointer in there may be used to write.
    pub(super) fn kept_by(&self, gr: &Graph) -> Option<(u32, Vec<u32>)> {
        if gr.id == 0 || gr.asy || gr.keeps {
            return None;
        }
        let outer = |n: u32| {
            let r = self.root(n);
            let x = &self.nodes[r as usize];
            (matches!(x.el, El::Var(_)) && x.own < gr.id).then_some(r)
        };
        let mut l: Vec<u32> = gr
            .sts
            .iter()
            .filter(|x| matches!(x.what, Do::Mut | Do::Set | Do::Move) && !self.behind_raw(x.node))
            .filter_map(|x| outer(x.node))
            .collect();
        // With `move` it has them all: by `&` only if it is an `Fn`.
        if gr.mv {
            if !l.is_empty() || self.fx.tl.once.contains(&gr.id) || self.fx.tl.changing.contains(&gr.id) {
                return None;
            }
        } else {
            l.sort_unstable();
            l.dedup();
        }
        Some((gr.id, l))
    }
    /// The place that the operand needs: as `act` does it.
    pub(super) fn needed(&self, n: u32) -> (u32, bool) {
        if self.nodes[n as usize].over {
            let (base, read) = self.lent(n);
            (base, !read)
        } else {
            (n, false)
        }
    }
    /// Is the place `to`, to which a pointer goes, one for a change?
    pub(super) fn for_change(&self, to: u32) -> bool {
        let t = self.ty(to);
        self.pointer(t) && self.g.deref(t).0 == MUTREF
    }
    /// Asks a pattern nothing that is read there? Not how many elements there are, nor which variant if there is one.
    pub(super) fn nothing_read(&self, n: u32) -> bool {
        let t = self.ty(n);
        t != Ty::NONE
            && mods(t) == 0
            && (matches!(self.g.tys[t], Tk::Slice(_) | Tk::Array(..))
                || self
                    .g
                    .adt(t)
                    .is_some_and(|a| a.is_enum() && a.nvariants == 1 && a.der & crate::attr::OPEN == 0))
    }
    /// Does the end of what is at `n` run a destructor for certain? One that a type parameter may have reaches no place
    /// that has a name here, so it does not matter.
    fn drops(&self, n: u32) -> bool {
        let t = self.ty(n);
        t != Ty::NONE && self.g.drops_now(t)
    }
    /// How the place `n` gets a new value: in one that has a destructor the old one goes first.
    pub(super) fn set_way(&self, n: u32) -> Way {
        if self.drops(n) {
            Way::Replace
        } else {
            Way::Set
        }
    }
    /// Does the end of the variable `n` use lifetimes in its type?
    pub(super) fn drop_uses(&mut self, n: u32) -> bool {
        let t = self.ty(n);
        if t == Ty::NONE || mods(t) != 0 {
            return false;
        }
        let about = self.about(t);
        about & LIVES != 0 && self.fx.drop_reaches(t).is_some()
            || about & OPEN != 0 && self.fx.tl.clos != 0 && self.fx.drop_reaches_captured(t)
    }
    /// What the statement does to its place, if that matters to a borrow.
    pub(super) fn way_of(&self, x: &St) -> Option<Way> {
        Some(match x.what {
            Do::Look if self.nothing_read(x.node) => return None,
            Do::Look => Way::Peek,
            Do::Copy => Way::Read,
            Do::Ref => Way::Share,
            Do::Mut if x.two => Way::Hold,
            Do::Mut => Way::Lend,
            Do::Set => self.set_way(x.node),
            Do::Move => Way::Move,
            Do::Dead => {
                if self.drops(x.node) {
                    Way::Drop
                } else {
                    Way::Dead
                }
            }
            _ => return None,
        })
    }

    /// Can it be that something conflicts with a borrow while that is in use? If not, there is nothing more to do.
    /// Without a graph the trail itself is looked at. `Look::danger` then says which borrows.
    pub fn risky(&mut self, gr: Option<&Graph>) -> bool {
        if self.g.full {
            return self.all_risky();
        }
        let l = std::mem::take(&mut self.fx.tl.l);
        let mut k = self.w.look.take().unwrap_or_default();
        k.danger.clear();
        k.cause.clear();
        if self.accesses(&l, gr, &mut k) {
            let one = gr.is_none();
            if one {
                self.events(&l, &mut k);
            }
            if !(one && self.meet(&l, &mut k, true)) {
                k.danger.clear();
                k.cause.clear();
                self.trees(&l, gr, &mut k);
                self.meet(&l, &mut k, false);
            }
        }
        if let Some(gr) = gr {
            for x in &mut k.danger {
                *x = gr.sts[*x as usize - 1].node;
            }
        }
        let r = !k.danger.is_empty();
        self.w.look = Some(k);
        self.fx.tl.l = l;
        r
    }
    /// Each borrow is looked at.
    #[cold]
    fn all_risky(&mut self) -> bool {
        let mut k = self.w.look.take().unwrap_or_default();
        k.cause.clear();
        k.danger.clear();
        let l = self.fx.tl.l.iter().zip(0..);
        k.danger
            .extend(l.filter(|(e, _)| matches!(e.k, K::Lend | K::Bind | K::ClosureEnd)).map(|x| x.1));
        self.w.look = Some(k);
        true
    }
    /// Is `n` behind an own `Deref` or `Index` that this pattern has called for already? That is `met`.
    pub(super) fn met(&self, met: &mut u32, mut n: u32) -> bool {
        if !self.nodes[n as usize].over {
            return false;
        }
        let mut over = n;
        while self.nodes[n as usize].par != NONE {
            if self.nodes[n as usize].el == El::Over {
                over = n;
            }
            n = self.nodes[n as usize].par;
        }
        std::mem::replace(met, over) == over
    }
    /// Goes through a body. In a graph the events are its notes, and the numbers are those of its statements, from 1
    /// on.
    #[inline(always)]
    fn walk(
        &mut self,
        l: &[Ev],
        gr: Option<&Graph>,
        want: impl Fn(u32) -> bool,
        mut f: impl FnMut(&mut Self, u32, Step),
    ) {
        if let Some(gr) = gr {
            for (i, x) in gr.sts.iter().enumerate() {
                let i = i as u32 + 1;
                if x.what == Do::Note {
                    f(self, i, Step::Event(&l[x.node as usize]));
                } else if want(self.root(x.node)) {
                    if let Some(way) = self.way_of(x) {
                        f(self, i, Step::Access(x.node, way));
                    }
                }
            }
            return;
        }
        let mut met = NONE;
        for (i, e) in l.iter().enumerate() {
            let i = i as u32;
            if matches!(e.k, K::Use | K::Look | K::Test | K::Ref | K::Mut | K::Set | K::Change)
                && !want(self.root(e.node))
            {
                continue;
            }
            let mut act = |me: &mut Self, n: u32, way: Way| {
                let (n, over) = me.needed(n);
                let way = if !over {
                    way
                } else if matches!(way, Way::Lend | Way::Hold | Way::Set | Way::Replace) {
                    Way::Lend
                } else {
                    Way::Share
                };
                f(me, i, Step::Access(n, way));
            };
            match e.k {
                K::Use => {
                    let way = if self.moves(e.node) { Way::Move } else { Way::Read };
                    act(self, e.node, way);
                }
                K::Look => act(self, e.node, Way::Read),
                K::Scrut => met = NONE,
                K::Test => {
                    if !self.met(&mut met, e.node) && !self.nothing_read(e.node) {
                        act(self, e.node, Way::Peek);
                    }
                }
                K::Ref => act(self, e.node, Way::Share),
                K::Mut => act(self, e.node, if e.x != 0 { Way::Hold } else { Way::Lend }),
                K::Set => {
                    let way = self.set_way(e.node);
                    act(self, e.node, way)
                }
                K::Change => {
                    act(self, e.node, Way::Read);
                    act(self, e.node, Way::Set);
                }
                K::Bind => {
                    let way = match (e.x & !OF_PARAM) as u32 {
                        REF => Way::Share,
                        MUTREF => Way::Lend,
                        _ => {
                            if self.moves(e.ty) {
                                Way::Move
                            } else {
                                Way::Read
                            }
                        }
                    };
                    if !self.met(&mut met, e.ty) {
                        act(self, e.ty, way);
                    }
                    f(self, i, Step::Event(e));
                }
                K::Dead => f(self, i, Step::Dead(e.node, e.ty, e.x != 0)),
                K::Loop => f(self, i, Step::Loop),
                K::Back => f(self, i, Step::Back),
                K::Give | K::Lend | K::Call | K::Told | K::Item | K::Guard | K::GuardEnd => f(self, i, Step::Event(e)),
                _ => {}
            }
        }
    }
    /// The borrow that event `e` makes: of which place, and where the pointer goes.
    pub(super) fn made_by(&self, e: &Ev) -> Option<(u32, u32)> {
        if e.k != K::Lend && !(e.k == K::Bind && matches!((e.x & !OF_PARAM) as u32, REF | MUTREF)) {
            return None;
        }
        // Also behind an own `Deref`: `&(*x)[1..]` of a `Pin<&mut &[T]>` does not need the `Pin`.
        if self.forgotten(e.ty) {
            return None;
        }
        let of = self.needed(e.ty).0;
        (!self.forgotten(of)).then_some((of, e.node))
    }
    /// The places that event `e` names.
    pub(super) fn names(&self, e: &Ev, f: &mut impl FnMut(u32)) {
        match e.k {
            K::Give | K::Bind | K::Lend | K::Item => {
                f(e.ty);
                f(e.node)
            }
            K::ClosureEnd | K::Told => f(e.node),
            K::Guard | K::GuardEnd => {
                for (to, of) in &self.fx.tl.holds[e.node as usize] {
                    if e.k == K::Guard {
                        f(*of);
                    }
                    f(*to);
                }
            }
            K::Call => {
                let c = &self.fx.tl.calls[e.node as usize];
                for n in &self.fx.tl.args[c.args.0 as usize..c.args.1 as usize] {
                    f(*n);
                }
                f(c.to);
            }
            _ => {}
        }
    }
    /// Collects borrows and accesses. False if no root has both a borrow and something that could conflict with it.
    fn accesses(&mut self, l: &[Ev], gr: Option<&Graph>, k: &mut Look) -> bool {
        k.borrows.clear();
        let mut held = false;
        let mut caught = vec![];
        let borrow = |me: &Self, i: u32, e: &Ev, two: bool, k: &mut Look| {
            if let Some((of, to)) = me.made_by(e) {
                k.borrows.push(Borrow {
                    at: i,
                    own: me.ends_with_variable(of),
                    dead: ALWAYS - 1,
                    of,
                    change: me.for_change(to),
                    two,
                    to,
                    from: i + 1,
                });
            }
        };
        if let Some(gr) = gr {
            for (i, x) in gr.sts.iter().enumerate() {
                if x.clo && matches!(x.what, Do::Ref | Do::Mut) {
                    caught.push((x.node, x.what == Do::Mut));
                }
                if x.what != Do::Note {
                    continue;
                }
                let e = &l[x.node as usize];
                if e.k == K::ClosureEnd {
                    for (of, change) in caught.drain(..) {
                        if !self.forgotten(of) {
                            k.borrows.push(Borrow {
                                at: i as u32 + 1,
                                own: self.ends_with_variable(of),
                                dead: ALWAYS - 1,
                                of,
                                change,
                                two: false,
                                to: e.node,
                                from: i as u32 + 2,
                            });
                        }
                    }
                }
                borrow(self, i as u32 + 1, e, i > 0 && gr.sts[i - 1].two, k);
            }
        } else {
            for (i, e) in l.iter().enumerate() {
                match e.k {
                    K::Mut => held = e.x != 0,
                    K::Lend | K::Bind => {
                        borrow(self, i as u32, e, held, k);
                        held = false;
                    }
                    _ => held = false,
                }
            }
        }
        if k.borrows.is_empty() {
            return false;
        }
        k.accesses.clear();
        k.ends.clear();
        k.loops.clear();
        for r in k.used.drain(..) {
            (k.list[r as usize], k.tail[r as usize], k.own[r as usize]) = (NONE, NONE, false);
        }
        if k.list.len() < self.nodes.len() {
            k.list.resize(self.nodes.len(), NONE);
            k.tail.resize(self.nodes.len(), NONE);
            k.own.resize(self.nodes.len(), false);
        }
        for b in &k.borrows {
            let r = self.root(b.of);
            if !std::mem::replace(&mut k.own[r as usize], true) {
                k.list[r as usize] = NONE - 1;
                k.used.push(r);
            }
        }
        if let Some(gr) = gr {
            gr.back(&mut k.loops);
        }
        let mut open = vec![];
        // Those whose change has not begun, and the next borrow.
        let (mut wait, mut next): (Vec<usize>, usize) = (vec![], 0);
        let own = std::mem::take(&mut k.own);
        self.walk(
            l,
            gr,
            |r| own[r as usize],
            |me, i, s| match s {
                Step::Loop => {
                    open.push(k.loops.len());
                    k.loops.push((i, NONE))
                }
                Step::Back => {
                    if let Some(o) = open.pop() {
                        k.loops[o].1 = i;
                    }
                }
                Step::Dead(from, to, brief) => k.ends.push((i, from, to, brief)),
                Step::Access(n, way) => {
                    if k.list[me.root(n) as usize] != NONE {
                        k.add(i, me.root(n), n, way, NONE);
                    }
                }
                Step::Event(e) => {
                    if !wait.is_empty() {
                        me.names(e, &mut |n| {
                            let Some(w) = wait.iter().position(|w| k.borrows[*w].to == n) else {
                                return;
                            };
                            let w = wait.swap_remove(w);
                            k.borrows[w].from = i + 1;
                            let (of, at) = (k.borrows[w].of, k.borrows[w].at);
                            k.add(i, me.root(of), of, Way::Lend, at);
                        });
                    }
                    while k.borrows.get(next).is_some_and(|b| b.at <= i) {
                        if k.borrows[next].two {
                            wait.push(next);
                        }
                        next += 1;
                    }
                }
            },
        );
        k.own = own;
        for l in &mut k.loops {
            if l.1 == NONE {
                l.1 = ALWAYS;
            }
        }
        let Look { borrows, accesses, list, tail, loops, ends, briefs, .. } = &mut *k;
        briefs.clear();
        for e in ends.iter().filter(|e| e.3) {
            briefs.extend(self.fx.tl.brief[e.1 as usize..e.2 as usize].iter().map(|n| (*n, e.0)));
        }
        briefs.sort_unstable();
        // From here on `tail` is the end that was found last for the variable: borrows before it have the same one.
        for b in borrows.iter() {
            tail[self.root(b.of) as usize] = 0;
        }
        borrows.retain_mut(|b| {
            if b.own {
                let of = self.root(b.of);
                let dead = &mut tail[of as usize];
                if *dead > b.at {
                    b.dead = *dead;
                    return true;
                }
                *dead = ALWAYS - 1;
                if let Some(e) = briefs.get(briefs.partition_point(|e| *e < (of, b.at))).filter(|e| e.0 == of) {
                    *dead = e.1;
                }
                let x = &self.nodes[of as usize];
                if x.el != El::Temp && x.way & PASSING == 0 && !self.fx.tl.kept.contains(&of) {
                    let mut later = ends[ends.partition_point(|e| e.0 < b.at)..].iter();
                    if let Some(e) = later.find(|e| !e.3 && e.1 <= of && of < e.2) {
                        *dead = e.0.min(*dead);
                    }
                }
                b.dead = *dead;
                return true;
            }
            let round = loops.iter().any(|l| l.0 < b.at && b.at < l.1);
            let mut at = if round {
                list[self.root(b.of) as usize]
            } else {
                self.first_from(accesses, self.root(b.of), b.at.saturating_sub(1))
            };
            // Many that conflict with nothing are not looked through for each borrow.
            for _ in 0..64 {
                let Some(a) = accesses.get(at as usize) else {
                    return false;
                };
                if (a.at > b.at || round) && a.by != b.at && self.clash(b, a) {
                    return true;
                }
                at = a.next;
            }
            true
        });
        !borrows.is_empty()
    }
    /// The first access to something in the variable `root` from event `from` on. Those of one variable are a list; all
    /// together are in the order of their events. The access that belongs to a borrow is the one just before it: from
    /// there on it is found at once.
    fn first_from(&self, l: &[Access], root: u32, from: u32) -> u32 {
        let at = l.partition_point(|a| a.at < from);
        l[at..]
            .iter()
            .position(|a| self.root(a.of) == root)
            .map_or(NONE, |i| (at + i) as u32)
    }
    fn clash(&self, b: &Borrow, a: &Access) -> bool {
        a.way.against(b.change) && self.meets(b.of, a.of, a.way.depth())
    }
    /// Which events name which variable, for `span`.
    fn events(&mut self, l: &[Ev], k: &mut Look) {
        let n = self.nodes.len();
        for (v, m) in [(&mut k.of_root, n), (&mut k.link, 2 * n), (&mut k.seen, 2 * n), (&mut k.first, n)] {
            v.clear();
            v.resize(m, NONE);
        }
        k.last.clear();
        k.last.resize(n, 0);
        for (v, m) in [(&mut k.known, l.len()), (&mut k.ever, 2 * n)] {
            v.clear();
            v.resize(m, false);
        }
        k.events.clear();
        k.links.clear();
        k.ways.clear();
        k.out.clear();
        k.steps = 0;
        for (i, e) in l.iter().enumerate() {
            let i = i as u32;
            match e.k {
                K::Use | K::Look | K::Ref | K::Mut | K::Set | K::Change => {
                    k.see(self.root(e.node), i);
                    if e.k == K::Set {
                        self.replaced(k, e.node);
                    }
                }
                K::Let | K::Unset => k.begins(e.node, i),
                K::Test => {
                    if !self.nothing_read(e.node) {
                        k.see(self.root(e.node), i)
                    }
                }
                K::Give | K::Lend | K::Call | K::Told | K::Item | K::Bind | K::Guard | K::GuardEnd => {
                    self.names(e, &mut |n| {
                        if n != NONE {
                            let r = self.root(n);
                            k.see(r, i);
                            k.events.push((i, k.of_root[r as usize]));
                            k.of_root[r as usize] = k.events.len() as u32 - 1;
                        }
                    })
                }
                _ => {}
            }
        }
        for i in 0..self.fx.tl.params.len() {
            let x = self.fx.tl.params[i].1;
            if self.living(x) {
                let r = self.root(x) as usize;
                (k.ever[r], k.ever[r + n]) = (true, true);
            }
        }
    }
    /// The place gets a new value. If the drop of the old one uses lifetimes, that has lived until now, perhaps since
    /// the last time round.
    fn replaced(&mut self, k: &mut Look, n: u32) {
        if self.drop_uses(n) {
            let r = self.root(n) as usize;
            k.first[r] = 0;
        }
    }
    /// From where to where a borrow whose pointer is at the node `from` is in use, as `trees` finds it for all, and the
    /// drop at the end of the last block. `mark` is another number each time. `None`: it takes too many steps.
    fn span(&mut self, l: &[Ev], k: &mut Look, from: u32, mark: u32) -> Option<(u32, u32, (u32, u32))> {
        let n = self.nodes.len() as u32;
        let (mut first, mut last, mut dropped) = (NONE, 0, (0, NONE));
        k.todo.clear();
        k.todo.push(from);
        k.seen[from as usize] = mark;
        while let Some(x) = k.todo.pop() {
            let r = x % n;
            k.steps += 1;
            if k.steps > 8 * n + 200 {
                return None;
            }
            // What its events do is worked out once.
            let mut i = std::mem::replace(&mut k.of_root[r as usize], NONE);
            while i != NONE {
                let (e, next) = k.events[i as usize];
                i = next;
                if !std::mem::replace(&mut k.known[e as usize], true) {
                    self.links(k, &l[e as usize]);
                }
            }
            for (a, b) in k.ways.drain(..) {
                k.links.push((b, k.link[a as usize]));
                k.link[a as usize] = k.links.len() as u32 - 1;
            }
            for a in k.out.drain(..) {
                k.ever[a as usize] = true;
            }
            if k.ever[x as usize] {
                return Some((0, ALWAYS, (0, NONE)));
            }
            (first, last) = (first.min(k.first[r as usize]), last.max(k.last[r as usize]));
            if x == r && self.drop_uses(r) {
                if let Some(at) = self.ends_at(k, r) {
                    (last, dropped) = (last.max(at), later(dropped, (at, r)));
                }
            }
            let mut i = k.link[x as usize];
            while i != NONE {
                let (to, next) = k.links[i as usize];
                k.steps += 1;
                if std::mem::replace(&mut k.seen[to as usize], mark) != mark {
                    k.todo.push(to);
                }
                i = next;
            }
        }
        Some((first, last, dropped))
    }
    /// The last end of a block with the variable `n` in it, or of a statement with such a value.
    fn ends_at(&self, k: &Look, n: u32) -> Option<u32> {
        let x = &self.nodes[n as usize];
        let named = x.el != El::Temp && x.way & PASSING == 0 && !self.fx.tl.kept.contains(&n);
        k.ends
            .iter()
            .rev()
            .find(|e| {
                if e.3 {
                    self.fx.tl.brief[e.1 as usize..e.2 as usize].contains(&n)
                } else {
                    named && e.1 <= n && n < e.2
                }
            })
            .map(|e| e.0)
    }
    /// Which places may hold the same borrows. Each variable has two nodes: the lifetimes in it, and, `outer`, the one
    /// of a pointer itself.
    fn trees(&mut self, l: &[Ev], gr: Option<&Graph>, k: &mut Look) {
        let n = self.nodes.len();
        let id = gr.map_or(0, |g| g.id);
        self.named_here(l, gr, k);
        let here = std::mem::take(&mut k.here);
        for v in [&mut k.up, &mut k.first, &mut k.last] {
            if v.len() < 2 * n {
                v.resize(2 * n, NONE);
            }
        }
        if k.dropped.len() < 2 * n {
            k.dropped.resize(2 * n, (0, NONE));
        }
        for r in &here {
            for r in [*r, *r + n as u32] {
                let i = r as usize;
                (k.up[i], k.first[i], k.last[i], k.dropped[i]) = (r, NONE, 0, (0, NONE));
            }
        }
        k.ways.clear();
        let mut always = NONE;
        let mut forever = |k: &mut Look, r: u32| {
            for r in [r, r + n as u32] {
                if always == NONE {
                    always = r
                } else {
                    k.tie(always, r)
                }
            }
        };
        if id == 0 {
            for i in 0..self.fx.tl.params.len() {
                let n = self.fx.tl.params[i].1;
                if self.living(n) {
                    forever(k, self.root(n));
                }
            }
        } else {
            for r in &here {
                if self.nodes[*r as usize].own != id {
                    forever(k, *r);
                }
            }
            for x in self.fx.tl.asked_of(id) {
                let r = self.root(x.1);
                if here.contains(&r) {
                    forever(k, r);
                }
            }
        }
        k.caught.clear();
        k.changed.clear();
        k.out.clear();
        if let Some(gr) = gr {
            for (i, x) in gr.sts.iter().enumerate() {
                if x.clo {
                    k.caught.push(x.node);
                    if x.what == Do::Mut {
                        k.changed.push(x.node);
                    }
                }
                if matches!(x.what, Do::Let | Do::Live) && k.up[self.root(x.node) as usize] != NONE {
                    k.begins(self.root(x.node), i as u32 + 1);
                }
                if x.what == Do::Note {
                    self.links(k, &l[x.node as usize]);
                }
            }
            self.walk(
                l,
                Some(gr),
                |_| true,
                |me, i, s| match s {
                    Step::Access(n, Way::Drop | Way::Dead) => {
                        if me.drop_uses(n) {
                            k.see(me.root(n), i)
                        }
                    }
                    Step::Access(n, way) => {
                        k.see(me.root(n), i);
                        if matches!(way, Way::Set | Way::Replace) {
                            me.replaced(k, n);
                        }
                    }
                    Step::Event(e) => me.names(e, &mut |n| {
                        if n != NONE {
                            k.see(me.root(n), i)
                        }
                    }),
                    _ => {}
                },
            );
        } else {
            for (i, e) in l.iter().enumerate() {
                let i = i as u32;
                if e.k == K::Set {
                    k.see(self.root(e.node), i);
                    self.replaced(k, e.node);
                    continue;
                }
                if matches!(e.k, K::Let | K::Unset) {
                    k.begins(e.node, i);
                    continue;
                }
                let mut see = |n: u32| {
                    if n != NONE {
                        k.see(self.root(n), i)
                    }
                };
                match e.k {
                    K::Use | K::Look | K::Ref | K::Mut | K::Change => see(e.node),
                    K::Test => {
                        if !self.nothing_read(e.node) {
                            see(e.node)
                        }
                    }
                    K::Give | K::Lend | K::Call | K::Told | K::Item | K::Bind | K::Guard | K::GuardEnd => {
                        self.names(e, &mut see);
                        self.links(k, e);
                    }
                    _ => {}
                }
            }
        }
        for i in 1..k.ways.len() {
            let (a, b) = (k.ways[i - 1], k.ways[i]);
            if a == (b.1, b.0) {
                k.tie(a.0, a.1);
            }
        }
        for r in &here {
            let r = *r as usize;
            (k.first[r + n], k.last[r + n]) = (k.first[r], k.last[r]);
        }
        for r in &here {
            if k.first[*r as usize] == NONE {
                continue;
            }
            for i in [*r, *r + n as u32] {
                let t = k.find(i) as usize;
                (k.first[t], k.last[t]) = (k.first[t].min(k.first[i as usize]), k.last[t].max(k.last[i as usize]));
            }
        }
        if gr.is_none() {
            self.dropped(k);
        }
        for n in std::mem::take(&mut k.out) {
            let t = k.find(n) as usize;
            k.last[t] = ALWAYS;
        }
        if always != NONE {
            let t = k.find(always) as usize;
            (k.first[t], k.last[t]) = (0, ALWAYS);
        }
        // Those that pass borrows to each other are one tree.
        let mut i = 0;
        for j in 0..k.ways.len() {
            let (a, b) = k.ways[j];
            if k.find(a) == k.find(b) {
                continue;
            }
            k.ways[i] = (a, b);
            i += 1;
        }
        k.ways.truncate(i);
        k.pass_on();
        k.here = here;
    }
    /// Which variables the graph names, or all if there is none.
    fn named_here(&self, l: &[Ev], gr: Option<&Graph>, k: &mut Look) {
        k.here.clear();
        k.whole = gr.is_none();
        let Some(gr) = gr else {
            return k.here.extend(0..self.nodes.len() as u32);
        };
        if k.is_here.len() < self.nodes.len() {
            k.is_here.resize(self.nodes.len(), false);
        }
        let Look { here, is_here, .. } = k;
        let mut name = |n: u32| {
            if n == NONE {
                return;
            }
            let r = self.root(n);
            if !std::mem::replace(&mut is_here[r as usize], true) {
                here.push(r);
            }
        };
        for x in &gr.sts {
            if x.what == Do::Note {
                self.names(&l[x.node as usize], &mut name);
            } else {
                name(x.node);
            }
        }
        // `Look::out` has what is not covariant too, but no other variables.
        for r in here.iter() {
            is_here[*r as usize] = false;
        }
    }
    /// The node of the pointer that is at the place `n`: its own one if that is a whole variable.
    pub(super) fn outer(&self, n: u32) -> u32 {
        let r = self.root(n);
        if n == r && self.pointer(self.ty(n)) {
            r + self.nodes.len() as u32
        } else {
            r
        }
    }
    /// Does a field of the type of the place live for ever, or the place itself?
    fn for_ever(&self, n: u32) -> bool {
        let t = self.ty(n);
        self.place_asks(&self.nodes[n as usize], self.about(t))
    }
    /// Is parameter `i` of `f` a pointer whose lifetime stands nowhere else in its signature?
    fn apart_in(&mut self, f: Option<FnId>, i: u32) -> bool {
        let Some(f) = f else { return false };
        if let Some(x) = self.fx.tl.known.apart.get(&f) {
            return *x >> i.min(63) & 1 != 0;
        }
        let g = self.g;
        let fun = &g.fns[f];
        let end = fun.sig + g.tok(fun.sig).payload();
        let named = |q: u32| g.tok(q).kind() == k::LIFE && !matches!(g.tok(q).payload(), s::UNDERSCORE | s::STATIC);
        let params = g.tylist.slice(fun.params as usize, fun.nparams as usize);
        let bits = if fun.sig == 0
            || self.pointer(fun.self_ty)
            || fun.derived()
            || fun.asyn
            || self.about(fun.ret) & (LIVES | OPEN) != 0
            || (fun.sig..end).any(named)
        {
            0
        } else {
            params
                .iter()
                .take(63)
                .enumerate()
                .filter(|(_, t)| self.pointer(**t))
                .fold(0u64, |r, (i, _)| r | 1 << i)
        };
        self.fx.tl.known.apart.insert(f, bits);
        bits >> i.min(63) & 1 != 0
    }
    /// The links that event `e` makes: where borrows pass, and which of the nodes live for ever.
    pub(super) fn links(&mut self, k: &mut Look, e: &Ev) {
        match e.k {
            K::Call | K::ClosureEnd => {
                k.named.clear();
                {
                    let named = &mut k.named;
                    self.names(e, &mut |n| named.push(n));
                }
                // The result, or the closure: all may be in it, and in what is not covariant.
                let to = k.named.pop().filter(|n| *n != NONE);
                // What it captures stands before it.
                if e.k == K::ClosureEnd {
                    k.named.append(&mut k.caught);
                } else {
                    k.changed.clear();
                }
                let mut one = to.map_or(NONE, |n| self.root(n));
                // What a closure is given by those that call it gets to its parameters.
                if e.k == K::ClosureEnd && k.whole {
                    let l = &self.fx.tl.closed;
                    let own = l.binary_search_by_key(&e.node, |x| x.0).map_or(NONE, |i| l[i].1);
                    for x in self.fx.tl.asked_of(own) {
                        let r = self.root(x.1);
                        k.ways
                            .extend([(one, r), (r, one), (one, self.outer(x.1)), (self.outer(x.1), one)]);
                    }
                }
                if let Some(to) = to {
                    k.ways.push((one, self.outer(to)));
                }
                let (f, said) = if e.k == K::Call {
                    let c = &self.fx.tl.calls[e.node as usize];
                    (c.f, c.said != 0)
                } else {
                    (None, false)
                };
                let mut forever = None;
                for i in 0..k.named.len() {
                    let n = k.named[i];
                    // What is captured behind a pointer takes the lifetime of that along.
                    if let (K::ClosureEnd, Some(to)) = (e.k, to) {
                        let r = self.root(n);
                        if r != n && self.living(r) {
                            let to = self.root(to);
                            k.ways.extend([(r, to), (self.outer(r), to)]);
                        }
                    }
                    if n == NONE || !self.living(n) && !self.open(n) {
                        continue;
                    }
                    let r = self.root(n);
                    if one == NONE {
                        one = r;
                    }
                    if e.k == K::ClosureEnd || !self.apart_in(f, i as u32) {
                        k.ways.push((self.outer(n), one));
                    }
                    // What a closure changes gets what it is given.
                    if to.is_some() && !k.changed.contains(&n) && self.one_way(n) {
                        k.ways.push((r, one));
                    } else {
                        k.both(one, r);
                    }
                    if e.k == K::Call
                        && *forever.get_or_insert_with(|| {
                            f.is_none()
                                || said
                                || f.is_some_and(|f| self.asks_ever(f))
                                || f.is_some_and(|f| self.fx.by_named_bound(f))
                                || f.is_some_and(|f| self.fx.takes_fn(f, self.fx.tl.calls[e.node as usize].gv))
                        })
                    {
                        k.out.extend([r, self.outer(n)]);
                    }
                }
            }
            K::Set | K::Use | K::GuardEnd => {}
            // These pointers are no loans of their own: see `Maker::hold`.
            K::Guard => {
                for i in 0..self.fx.tl.holds[e.node as usize].len() {
                    let (node, ty) = self.fx.tl.holds[e.node as usize][i];
                    self.links(k, &Ev { k: K::Lend, x: 0, tk: e.tk, node, ty });
                }
            }
            K::Told => {
                if self.living(e.node) {
                    k.out.extend([self.root(e.node), self.outer(e.node)]);
                }
            }
            _ => {
                let (a, b) = (e.ty, e.node);
                if a == NONE {
                    return;
                }
                let (r, inside) = (self.root(a), self.living(a) || self.open(a));
                let made = self.made_by(e).is_some();
                if b == NONE {
                    return if inside || made || a != r && self.living(r) {
                        k.out.extend([r, self.outer(a)])
                    };
                }
                let to = self.root(b);
                let forever = matches!(self.nodes[to as usize].el, El::Static) || self.asks && self.for_ever(b);
                if forever {
                    k.out.extend([r, self.outer(a)]);
                }
                if matches!(self.nodes[r as usize].el, El::Static | El::Frozen(_)) {
                    return;
                }
                if e.k == K::Lend || e.k == K::Bind && matches!((e.x & !OF_PARAM) as u32, REF | MUTREF) {
                    // A pointer to what is behind another one lives no longer than that.
                    if a != r && self.living(r) {
                        k.ways.extend([(r, self.outer(b)), (self.outer(r), self.outer(b))]);
                    }
                    if !inside {
                        return;
                    }
                    let from = [r, self.outer(a)];
                    if !self.for_change(b) && self.one_way(a) {
                        k.ways.extend(from.map(|x| (x, to)));
                    } else {
                        for x in from {
                            k.both(x, to);
                        }
                    }
                } else if inside {
                    k.ways.push((self.outer(a), self.outer(b)));
                    if self.one_way(a) {
                        k.ways.push((r, to));
                    } else {
                        k.both(r, to);
                    }
                }
            }
        }
    }
    /// Does nothing get into what is of the type of the place, as all its lifetimes are covariant?
    pub(super) fn one_way(&mut self, n: u32) -> bool {
        let t = self.ty(n);
        t != Ty::NONE && !t.is_local() && self.nodes[n as usize].way & OPENS == 0 && self.shrinks(t)
    }
    /// The ends of blocks where a drop uses what is in a tree.
    fn dropped(&mut self, k: &mut Look) {
        for i in 0..k.ends.len() {
            let (at, from, to, brief) = k.ends[i];
            for n in from..to {
                let n = if brief { self.fx.tl.brief[n as usize] } else { n };
                let x = &self.nodes[n as usize];
                if x.par != NONE
                    || !brief && (x.el == El::Temp || x.way & PASSING != 0)
                    || !self.drop_uses(n)
                    || !brief && self.fx.tl.kept.contains(&n)
                {
                    continue;
                }
                let t = k.find(n) as usize;
                k.last[t] = k.last[t].max(at);
                k.dropped[t] = later(k.dropped[t], (at, n));
            }
        }
    }
    /// Is the place in a variable, not behind a pointer? A borrow must not outlive it then.
    pub(super) fn on_stack(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let up = self.nodes[n as usize].par;
            // What is in a `Box` goes with it.
            if self.nodes[n as usize].el == El::Deref && (self.ty(up) == Ty::NONE || mods(self.ty(up)) != 0) {
                return false;
            }
            n = up;
        }
        matches!(self.nodes[n as usize].el, El::Var(_) | El::Value) && !self.fx.tl.forever.contains(&n)
            || self.nodes[n as usize].way & PASSING != 0
    }
    /// May the end of its variable change the place, though that is behind a pointer? As in `*v.0` if the type of `v`
    /// has a destructor.
    pub(super) fn drop_meets(&self, mut n: u32) -> bool {
        let mut met = false;
        while self.nodes[n as usize].par != NONE {
            let x = &self.nodes[n as usize];
            let up = self.ty(x.par);
            match x.el {
                El::Deref if self.pointer(up) => met = false,
                El::Field(f) if f & PART == 0 && up != Ty::NONE && mods(up) == 0 => {
                    met |= self.g.adt(up).is_some_and(|a| a.drop.is_some())
                }
                _ => {}
            }
            n = x.par;
        }
        met && self.on_stack(n)
    }
    /// Must a borrow of the place end before its variable does?
    pub(super) fn ends_with_variable(&self, n: u32) -> bool {
        self.on_stack(n) || self.drop_meets(n)
    }
    /// May the place hold a borrow?
    pub(super) fn holds(&self, n: u32) -> bool {
        self.nodes[n as usize].way & (LIVING | OPENS) != 0
    }
    /// Are there lifetimes in the type of the place?
    pub(super) fn living(&self, n: u32) -> bool {
        self.nodes[n as usize].way & LIVING != 0
    }
    /// Is there a closure or a parameter in the type of the place, in which borrows may be?
    pub(super) fn open(&self, n: u32) -> bool {
        n != NONE && self.fx.tl.clos != 0 && self.nodes[n as usize].way & OPENS != 0
    }
    /// Which borrows have an access that conflicts with them while their tree is still named later? `one`: only what
    /// they pass to is looked at; false if that is too much.
    fn meet(&mut self, l: &[Ev], k: &mut Look, one: bool) -> bool {
        for i in 0..k.borrows.len() {
            let to = self.outer(k.borrows[i].to);
            let (first, last, dropped) = if one {
                match self.span(l, k, to, i as u32) {
                    Some(x) => x,
                    None => return false,
                }
            } else {
                let t = k.find(to) as usize;
                (k.first[t], k.last[t], k.dropped[t])
            };
            let b = &k.borrows[i];
            let (mut from, mut end) = (b.at + 1, last);
            for l in &k.loops {
                if first > l.0 || l.1 < b.at {
                    continue;
                }
                if l.0 < b.at {
                    from = from.min(l.0);
                }
                // What is used in a loop is used the next time round.
                if l.0 < last {
                    end = end.max(l.1);
                }
            }
            // In one block the last variable goes first. A drop of what is lent itself is too late as well.
            let of = self.root(b.of);
            let after = dropped.0 == b.dead && dropped.1 <= of;
            if b.own && (end > b.dead || after) {
                k.danger.push(b.at);
                k.cause.push((b.dead, end));
                continue;
            }
            let mut at = self.first_from(&k.accesses, of, from.min(b.at.saturating_sub(1)));
            while let Some(a) = k.accesses.get(at as usize) {
                if a.at > end {
                    break;
                }
                // Before its change begins it is like a `&`.
                let held = a.at > b.at && a.at < b.from && !a.way.against(false);
                if a.at >= from && a.by != b.at && !held && self.clash(b, a) {
                    k.danger.push(b.at);
                    k.cause.push((a.at, end));
                    break;
                }
                at = a.next;
            }
        }
        true
    }

    // ------------------------------------------------------------ places
    /// `borrow_conflicts_with_place`: does something that needs `a` meet the borrow of place `b`? Two elements by an
    /// index may be the same.
    pub fn meets(&self, b: u32, a: u32, depth: Depth) -> bool {
        if a == b {
            return true;
        }
        if self.root(a) != self.root(b) {
            return false;
        }
        let (mut x, mut y) = (vec![], vec![]);
        for (l, mut n) in [(&mut x, b), (&mut y, a)] {
            while self.nodes[n as usize].par != NONE {
                l.push(n);
                n = self.nodes[n as usize].par;
            }
        }
        while let (Some(p), Some(q)) = (x.last().copied(), y.last().copied()) {
            if p != q {
                match self.apart(p, q) {
                    Some(true) => return false,
                    Some(false) => return true,
                    None => {}
                }
            }
            x.pop();
            y.pop();
        }
        // What is left of the way to the borrowed place.
        for n in x.into_iter().rev() {
            let p = &self.nodes[n as usize];
            let up = self.ty(p.par);
            match p.el {
                El::Deref | El::Over if depth == Depth::Shallow => return false,
                El::Deref if depth == Depth::Drop && self.pointer(up) => return false,
                El::Field(f)
                    if f & PART == 0
                        && depth == Depth::Drop
                        && up != Ty::NONE
                        && mods(up) == 0
                        && self.g.adt(up).is_some_and(|a| a.drop.is_some()) =>
                {
                    return true
                }
                _ => {}
            }
        }
        true
    }
    /// Two different steps from the same place. `Some(true)`: to places that have nothing in common, `Some(false)`: to
    /// one memory in any case.
    fn apart(&self, p: u32, q: u32) -> Option<bool> {
        let (x, y) = (&self.nodes[p as usize], &self.nodes[q as usize]);
        let range = |e: El| match e {
            El::At(i, _) if i & 1 == 0 => Some((i / 2, i / 2 + 1)),
            El::Rest(i) => Some(self.fx.tl.ranges[i as usize]),
            _ => None,
        };
        match (x.el, y.el) {
            // The same step from what may be the same element.
            (El::Field(f), El::Field(g)) if f == g => None,
            (El::Field(f), El::Field(_)) => {
                let up = self.ty(x.par);
                Some(
                    !(f & PART == 0
                        && up != Ty::NONE
                        && mods(up) == 0
                        && self.g.adt(up).is_some_and(|a| a.repr & crate::attr::UNION != 0)),
                )
            }
            // By the start and by the end they may be the same one, unless there are too many between them.
            (El::At(i, n), El::At(j, m)) if (i ^ j) & 1 != 0 => (i / 2 + j / 2 < n.max(m)).then_some(true),
            (El::At(i, _), El::At(j, _)) => (i != j).then_some(true),
            (El::Tail(_), El::Tail(_)) => None,
            (El::Tail(r), El::At(i, _)) | (El::At(i, _), El::Tail(r)) => {
                let (from, end) = self.fx.tl.ranges[r as usize];
                (if i & 1 == 0 { i / 2 < from } else { i / 2 <= end }).then_some(true)
            }
            (El::At(..) | El::Rest(_), El::At(..) | El::Rest(_)) => {
                let (Some(a), Some(b)) = (range(x.el), range(y.el)) else {
                    return Some(true);
                };
                (a.0 >= b.1 || b.0 >= a.1).then_some(true)
            }
            _ => None,
        }
    }
}
