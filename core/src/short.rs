//! Which bodies have surely no conflict of borrows, by one look at their trail from its end: when a borrow is met, all
//! later uses are known, those of its pointer and those of what it borrows. In doubt the body is one for `loans.rs`,
//! which this only spares work: what is fine here has no danger there.
use super::{graph::*, loans::*, trail::*, *};

/// What is known of a variable at the event that is looked at. As in `loans.rs` it has two nodes: the lifetimes in it,
/// and that of a pointer itself.
#[derive(Clone, Copy)]
struct Spot {
    /// Until when what is in each node now is in use, 0 for not at all.
    last: [u32; 2],
    /// Where its block ends.
    dead: u32,
    /// The next access to it, in `Short::accesses`, and the next event that names it.
    access: u32,
    near: u32,
    /// The next event by which something gets into it.
    got: u32,
}
const NEW: Spot = Spot { last: [0; 2], dead: ALWAYS - 1, access: NONE, near: NONE, got: NONE };
struct Access {
    at: u32,
    of: u32,
    way: Way,
    next: u32,
}

#[derive(Default)]
pub struct Short {
    spots: Vec<Spot>,
    accesses: Vec<Access>,
    /// The borrows so far: event, variable, and until when.
    borrows: Vec<(u32, u32, u32)>,
    /// The loops around the event: the first place that begins in it, and its end.
    pub(super) loops: Vec<(u32, u32)>,
    /// Per loop, in the order of their ends, that place.
    begins: Vec<u32>,
    /// The events that say something about borrows, and whether there is a borrow. `Maker::straight` finds them.
    pub(super) events: Vec<u32>,
    pub(super) some: bool,
}
impl Short {
    pub(super) fn clear(&mut self) {
        self.events.clear();
        self.begins.clear();
        self.loops.clear();
        self.some = false;
    }
    /// Event `i` begins a loop, before the first place in which is `node`; or one ends.
    pub(super) fn enter(&mut self, i: u32, node: u32) {
        self.events.push(i);
        self.loops.push((node, 0));
    }
    pub(super) fn leave(&mut self, i: u32) {
        self.events.push(i);
        self.begins.extend(self.loops.pop().map(|x| x.0));
    }
    /// Until when the variable `r` is in use if the event `at` names it: until the end of the outermost loop that it is
    /// there before.
    fn until(&self, r: u32, at: u32) -> u32 {
        self.loops.iter().find(|l| r < l.0).map_or(at, |l| l.1)
    }
    fn access(&mut self, r: u32, at: u32, of: u32, way: Way) {
        let i = self.accesses.len() as u32;
        self.accesses
            .push(Access { at, of, way, next: std::mem::replace(&mut self.spots[r as usize].access, i) });
    }
}

impl Maker<'_, '_> {
    /// Is there surely nothing that conflicts with a borrow in use? For a body without closures.
    pub(super) fn fine(&mut self, l: &[Ev], k: &mut Look) -> bool {
        // Without a borrow there is nothing to conflict with.
        if !k.short.some {
            return true;
        }
        let mut s = std::mem::take(&mut k.short);
        s.spots.clear();
        s.spots.resize(self.nodes.len(), NEW);
        s.accesses.clear();
        s.borrows.clear();
        s.loops.clear();
        k.ways.clear();
        k.out.clear();
        for i in 0..self.fx.tl.params.len() {
            let n = self.fx.tl.params[i].1;
            if self.living(n) {
                s.spots[self.root(n) as usize].last = [ALWAYS; 2];
            }
        }
        let events = std::mem::take(&mut s.events);
        let r = events.iter().rev().all(|i| self.fine_at(l, *i as usize, k, &mut s));
        s.events = events;
        k.short = s;
        r
    }
    fn fine_at(&mut self, l: &[Ev], i: usize, k: &mut Look, s: &mut Short) -> bool {
        let (e, at) = (&l[i], i as u32);
        let n = e.node;
        let way = match e.k {
            K::Use => {
                if self.moves(n) {
                    Way::Move
                } else {
                    Way::Read
                }
            }
            K::Look => Way::Read,
            K::Test => {
                if self.nothing_read(n) {
                    return true;
                } else {
                    Way::Peek
                }
            }
            K::Ref => Way::Share,
            K::Mut => {
                if e.x != 0 {
                    Way::Hold
                } else {
                    Way::Lend
                }
            }
            K::Set => self.set_way(n),
            K::Change => {
                self.touch(s, at, n, Way::Set);
                Way::Read
            }
            K::Give | K::Lend | K::Call | K::Told | K::Item | K::Bind | K::Guard | K::GuardEnd => {
                if !self.flows(l, i, k, s) {
                    return false;
                }
                if e.k == K::Bind {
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
                    self.touch(s, at, e.ty, way);
                }
                return true;
            }
            K::Dead => {
                self.end_here(s, at, e);
                return true;
            }
            K::Back => {
                let Some(begin) = s.begins.pop() else { return false };
                s.loops.push((begin, at));
                return true;
            }
            K::Loop => return s.loops.pop().is_some(),
            _ => return true,
        };
        self.touch(s, at, n, way);
        true
    }
    /// The place `n` is accessed: as `Maker::walk` says it.
    #[inline]
    fn touch(&self, s: &mut Short, at: u32, n: u32, way: Way) {
        let r = self.root(n);
        let to = s.until(r, at);
        let x = &mut s.spots[r as usize];
        (x.last, x.near) = ([x.last[0].max(to), x.last[1].max(to)], at);
        if !self.nodes[r as usize].lent {
            return;
        }
        let (n, over) = self.needed(n);
        s.access(
            r,
            at,
            n,
            if !over {
                way
            } else if matches!(way, Way::Lend | Way::Hold | Way::Set | Way::Replace) {
                Way::Lend
            } else {
                Way::Share
            },
        );
    }
    /// Variables end; a drop may use what is in them.
    fn end_here(&mut self, s: &mut Short, at: u32, e: &Ev) {
        for n in e.node..e.ty {
            let n = if e.x != 0 { self.fx.tl.brief[n as usize] } else { n };
            let x = &self.nodes[n as usize];
            if x.par != NONE || e.x == 0 && (x.el == El::Temp || x.way & PASSING != 0 || self.fx.tl.kept.contains(&n)) {
                continue;
            }
            s.spots[n as usize].dead = at;
            if x.way & LIVING != 0 && self.drop_uses(n) {
                let last = &mut s.spots[n as usize].last;
                *last = [last[0].max(at), last[1].max(at)];
            }
        }
    }
    /// Event `i` passes values on, and may make a borrow.
    fn flows(&mut self, l: &[Ev], i: usize, k: &mut Look, s: &mut Short) -> bool {
        let (e, at) = (&l[i], i as u32);
        let made = if matches!(e.k, K::Lend | K::Bind) {
            self.made_by(e)
        } else {
            None
        };
        let begins = made.map_or(NONE, |(_, to)| s.spots[self.root(to) as usize].near);
        self.names(e, &mut |n| {
            if n != NONE {
                let r = self.root(n);
                let to = s.until(r, at);
                let x = &mut s.spots[r as usize];
                (x.last, x.near) = ([x.last[0].max(to), x.last[1].max(to)], at);
            }
        });
        if !self.passes_nothing(e) && !self.passes_on(k, s, e, at) {
            return false;
        }
        let Some((of, to)) = made else { return true };
        let two = e.k == K::Lend && i > 0 && l[i - 1].k == K::Mut && l[i - 1].x != 0;
        self.borrow_fine(
            s,
            at,
            of,
            self.outer(to),
            self.for_change(to),
            if two && begins != NONE { begins } else { at },
        )
    }
    /// May the place hold a borrow?
    pub(super) fn holds(&self, n: u32) -> bool {
        self.nodes[n as usize].way & (LIVING | OPENS) != 0
    }
    /// Does surely no borrow get from one place to another by event `e`, and is nothing asked to live for ever? It says
    /// of the most common ones what `Maker::links` finds.
    fn passes_nothing(&mut self, e: &Ev) -> bool {
        match e.k {
            K::Call => {
                let c = self.fx.tl.calls[e.node as usize];
                if c.said != 0 || c.to != NONE && self.holds(c.to) {
                    return false;
                }
                // Without a result there are only the arguments: what gets from one into another.
                let (mut some, mut open) = (0, false);
                for i in c.args.0..c.args.1 {
                    let n = self.fx.tl.args[i as usize];
                    if n == NONE || !self.holds(n) {
                        continue;
                    }
                    some += 1;
                    open |= !self.one_way(n);
                }
                some == 0 || (some == 1 || !open) && c.f != NONE && !self.asks_ever(c.f)
            }
            K::Give | K::Lend => {
                let (a, b) = (e.ty, e.node);
                if a == NONE
                    || b == NONE
                    || self.asks
                    || self.holds(a)
                    || matches!(self.nodes[self.root(b) as usize].el, El::Static)
                {
                    return false;
                }
                let r = self.root(a);
                e.k == K::Give || a == r || !self.living(r)
            }
            _ => false,
        }
    }
    /// What the places that event `e` names hold is in use as long as what it gets into.
    fn passes_on(&mut self, k: &mut Look, s: &mut Short, e: &Ev, at: u32) -> bool {
        self.links(k, e);
        // The result only stands for what the arguments have in common if it can hold none of it.
        let to = if e.k == K::Call {
            self.fx.tl.calls[e.node as usize].to
        } else {
            NONE
        };
        let kept = if to != NONE && !self.holds(to) {
            let x = &mut s.spots[self.root(to) as usize];
            Some(std::mem::replace(&mut x.last, [0; 2]))
        } else {
            None
        };
        let r = self.spread(k, s, at);
        if let Some(last) = kept {
            s.spots[self.root(to) as usize].last = last;
        }
        r
    }
    fn spread(&mut self, k: &mut Look, s: &mut Short, at: u32) -> bool {
        let n = self.nodes.len() as u32;
        let root = |x: u32| (if x < n { x } else { x - n }) as usize;
        for x in k.out.drain(..) {
            let x = &mut s.spots[root(x)];
            // What gets in later would have to live for ever, too.
            if x.got != NONE {
                k.ways.clear();
                return false;
            }
            x.last = [ALWAYS; 2];
        }
        if !k.ways.is_empty() {
            // What gets into one of them later is in the others as well, if they are still in use then.
            for (a, b) in &k.ways {
                for g in [root(*a), root(*b)] {
                    let got = s.spots[g].got;
                    if got != NONE
                        && k.ways.iter().any(|w| {
                            [w.0, w.1].into_iter().any(|x| {
                                let r = root(x);
                                r != g && s.spots[r].last.iter().any(|t| *t >= got)
                                    || r == g && s.spots[r].last[0] != s.spots[r].last[1]
                            })
                        })
                    {
                        k.ways.clear();
                        return false;
                    }
                }
            }
            let node = |x: u32| (root(x), (x >= n) as usize);
            let mut more = true;
            while std::mem::take(&mut more) {
                for (a, b) in k.ways.iter().rev() {
                    let ((a, i), (b, j)) = (node(*a), node(*b));
                    let last = s.spots[b].last[j];
                    if last > s.spots[a].last[i] {
                        s.spots[a].last[i] = last;
                        more = true;
                    }
                }
            }
            for (_, b) in k.ways.drain(..) {
                s.spots[root(b)].got = at;
            }
        }
        true
    }
    /// The borrow of `of` made by event `at`, whose pointer goes to the node `to`. `change`: it is for one, which
    /// begins with event `begins`.
    fn borrow_fine(&mut self, s: &mut Short, at: u32, of: u32, to: u32, change: bool, begins: u32) -> bool {
        let n = self.nodes.len() as u32;
        let end = s.spots[(to % n) as usize].last[(to >= n) as usize];
        // It may still be in use the next time round.
        if s.loops.last().is_some_and(|l| end >= l.1) {
            return false;
        }
        let r = self.root(of);
        let x = &s.spots[r as usize];
        if end >= x.dead && self.ends_with_variable(of) {
            return false;
        }
        let (mut i, mut left) = (x.access, 64);
        while let Some(a) = s.accesses.get(i as usize) {
            if a.at > end {
                break;
            }
            left -= 1;
            // Before its change begins it is like a `&`.
            let held = a.at < begins && !a.way.against(false);
            if left == 0 || a.at > at && !held && a.way.against(change) && self.meets(of, a.of, a.way.depth()) {
                return false;
            }
            i = a.next;
        }
        if begins > at {
            // The change is an access of its own there, to those that were borrowed in between.
            if s.borrows
                .iter()
                .rev()
                .take_while(|b| b.0 < begins)
                .any(|b| b.1 == r && b.2 >= begins)
            {
                return false;
            }
            s.access(r, at, of, Way::Lend);
        }
        s.borrows.push((at, r, end));
        true
    }
}
