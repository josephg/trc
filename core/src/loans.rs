//! Borrows that something conflicts with. `risky` is a short look at the trail that clears most bodies; for the others a log is written, on which `solve` decides.
//! What conflicts with what is as in `check_access_for_conflict` and places_conflict.rs of rustc 1.100.1.
use super::{graph::*, trail::*, *};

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
enum Way {
    Read,
    /// It is borrowed for a change.
    Lend,
    Set,
    Move,
}
/// A borrow in the trail: the event, the place that is borrowed, for a change?, the place of the pointer.
struct Borrow { ev: u32, of: u32, change: bool, to: u32 }
/// An access: the event, the place, what it does, and the next one of the same root.
struct Access { ev: u32, of: u32, way: Way, next: u32 }

/// Memory for `risky`, by places.
#[derive(Default)]
pub struct Look {
    /// Per place: those that a borrow may pass between are one tree.
    up: Vec<u32>,
    /// The first and the last event that names one of the tree.
    first: Vec<u32>,
    last: Vec<u32>,
    /// Per root its accesses.
    list: Vec<u32>,
    tail: Vec<u32>,
    accesses: Vec<Access>,
    borrows: Vec<Borrow>,
    loops: Vec<(u32, u32)>,
}
impl Look {
    fn find(&mut self, mut n: u32) -> u32 {
        while self.up[n as usize] != n {
            self.up[n as usize] = self.up[self.up[n as usize] as usize];
            n = self.up[n as usize];
        }
        n
    }
    fn tie(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        self.up[a.max(b) as usize] = a.min(b);
    }
}
/// For ever: the tree of what comes from outside of the body or leaves it.
const ALWAYS: u32 = u32::MAX - 1;

impl Maker<'_, '_> {
    fn root(&self, n: u32) -> u32 { self.nodes[n as usize].root }
    fn named(&self, n: u32) -> bool { matches!(self.nodes[self.root(n) as usize].el, El::Var(_) | El::Value | El::Temp) }
    /// May a borrow of this place be forgotten? Behind a `&` or a raw pointer nothing that is done to the way there matters (`ignore_borrow`).
    fn forgotten(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let x = &self.nodes[n as usize];
            n = x.par;
            if x.el == El::Deref && self.pointer(self.ty(n)) && self.g.deref(self.ty(n)).0 != MUTREF { return true; }
        }
        !self.named(n)
    }
    /// The place that the operand needs: as `act` does it.
    fn needed(&self, n: u32) -> (u32, bool) { if self.nodes[n as usize].over { let (base, read) = self.lent(n); (base, !read) } else { (n, false) } }

    /// Can it be that something conflicts with a borrow while that is in use? If not, there is nothing more to do.
    pub fn risky(&mut self) -> bool {
        let l = std::mem::take(&mut self.fx.tl.l);
        let mut k = std::mem::take(&mut self.look);
        let r = self.accesses(&l, &mut k) && { self.trees(&l, &mut k); self.meet(&mut k) };
        self.look = k;
        self.fx.tl.l = l;
        r
    }
    /// Collects borrows and accesses. False if no root has both a borrow and something that could conflict with it.
    fn accesses(&mut self, l: &[Ev], k: &mut Look) -> bool {
        k.borrows.clear();
        for (i, e) in l.iter().enumerate() {
            let (of, to) = match e.k {
                K::Lend => (e.ty, e.node),
                K::Bind if matches!((e.x & !OF_PARAM) as u32, REF | MUTREF) => (e.ty, e.node),
                _ => continue,
            };
            let t = self.ty(to);
            let change = self.pointer(t) && self.g.deref(t).0 == MUTREF;
            let of = self.needed(of).0;
            if !self.forgotten(of) { k.borrows.push(Borrow { ev: i as u32, of, change, to }); }
        }
        if k.borrows.is_empty() { return false; }
        k.accesses.clear();
        k.loops.clear();
        k.list.clear();
        k.list.resize(self.nodes.len(), NONE);
        k.tail.clear();
        k.tail.resize(self.nodes.len(), NONE);
        for b in &k.borrows { k.list[self.root(b.of) as usize] = NONE - 1; }
        let mut open = vec![];
        for (i, e) in l.iter().enumerate() {
            let (n, way) = match e.k {
                K::Loop => { open.push(k.loops.len()); k.loops.push((i as u32, NONE)); continue }
                K::Back => { if let Some(o) = open.pop() { k.loops[o].1 = i as u32; } continue }
                K::Use => (e.node, if self.moves(e.node) { Way::Move } else { Way::Read }),
                K::Look | K::Test | K::Ref => (e.node, Way::Read),
                K::Mut => (e.node, Way::Lend),
                K::Set | K::Change => (e.node, Way::Set),
                K::Bind => (e.ty, match (e.x & !OF_PARAM) as u32 { REF => Way::Read, MUTREF => Way::Lend, _ => if self.moves(e.ty) { Way::Move } else { Way::Read } }),
                _ => continue,
            };
            let root = self.root(n) as usize;
            if k.list[root] == NONE { continue; }
            let (n, over) = self.needed(n);
            let way = if over { if matches!(way, Way::Lend | Way::Set) { Way::Lend } else { Way::Read } } else { way };
            let at = k.accesses.len() as u32;
            k.accesses.push(Access { ev: i as u32, of: n, way, next: NONE });
            if k.tail[root] == NONE { k.list[root] = at; } else { k.accesses[k.tail[root] as usize].next = at; }
            k.tail[root] = at;
        }
        let Look { borrows, accesses, list, loops, .. } = &mut *k;
        borrows.retain(|b| {
            let round = loops.iter().any(|l| l.0 < b.ev && b.ev < l.1);
            let mut at = list[self.root(b.of) as usize];
            while let Some(a) = accesses.get(at as usize) {
                if (a.ev > b.ev || round) && (b.change || a.way != Way::Read) && self.meets(b.of, a.of, if a.way == Way::Set { Depth::Shallow } else { Depth::Deep }) { return true; }
                at = a.next;
            }
            false
        });
        !borrows.is_empty()
    }
    /// Which places may hold the same borrows.
    fn trees(&mut self, l: &[Ev], k: &mut Look) {
        let n = self.nodes.len();
        k.up.clear();
        k.up.extend(0..n as u32);
        let mut always = NONE;
        let mut forever = |k: &mut Look, n: u32| if always == NONE { always = n } else { k.tie(always, n) };
        for i in 0..self.fx.tl.params.len() { let n = self.fx.tl.params[i].1; if self.lives_in(n) { forever(k, self.root(n)); } }
        let mut open: Vec<(u32, u32)> = vec![];
        for e in l {
            let (a, b) = match e.k {
                K::Give => (e.ty, e.node),
                K::Bind | K::Lend => (e.ty, e.node),
                K::Item => (e.node, e.ty),
                K::Closure => { open.push((e.node, self.fx.tl.nodes.len() as u32)); continue }
                K::Call => {
                    let c = std::mem::take(&mut self.fx.tl.calls[e.node as usize]);
                    let mut one = NONE;
                    for n in c.args.iter().copied().chain([c.to]) {
                        if n == NONE || !self.lives_in(n) { continue; }
                        if one == NONE { one = self.root(n); } else { k.tie(one, self.root(n)); }
                    }
                    self.fx.tl.calls[e.node as usize] = c;
                    continue;
                }
                _ => continue,
            };
            if a == NONE || a as usize >= n || !self.lives_in(a) && e.k != K::Lend { continue; }
            if b == NONE { forever(k, self.root(a)); continue; }
            if matches!(self.nodes[self.root(a) as usize].el, El::Static | El::Frozen(_)) || !self.lives_in(a) { continue; }
            k.tie(self.root(a), self.root(b));
        }
        k.first.clear();
        k.first.resize(n, NONE);
        k.last.clear();
        k.last.resize(n, 0);
        for (i, e) in l.iter().enumerate() {
            let mut see = |n: u32| {
                if n as usize >= self.nodes.len() { return; }
                let t = k.find(self.nodes[n as usize].root) as usize;
                k.first[t] = k.first[t].min(i as u32);
                k.last[t] = i as u32;
            };
            match e.k {
                K::Use | K::Look | K::Test | K::Ref | K::Mut | K::Set | K::Change | K::ClosureEnd | K::Scrut => see(e.node),
                K::Give | K::Bind | K::Lend | K::Item => { see(e.node); see(e.ty) }
                K::Call => { let c = &self.fx.tl.calls[e.node as usize]; for a in &c.args { see(*a); } see(c.to) }
                _ => {}
            }
        }
        if always != NONE { let t = k.find(always) as usize; (k.first[t], k.last[t]) = (0, ALWAYS); }
    }
    /// Is there an access that conflicts with a borrow whose tree is still named later?
    fn meet(&mut self, k: &mut Look) -> bool {
        if self.fx.tl.clos != 0 { return true; }
        for i in 0..k.borrows.len() {
            let (ev, of, change, to) = { let b = &k.borrows[i]; (b.ev, b.of, b.change, b.to) };
            let t = k.find(self.root(to)) as usize;
            let (mut from, mut end) = (ev + 1, k.last[t]);
            for l in &k.loops { if l.0 < ev && ev < l.1 && k.first[t] < l.0 { (from, end) = (from.min(l.0), end.max(l.1)); } }
            let mut at = k.list[self.root(of) as usize];
            while let Some(a) = k.accesses.get(at as usize) {
                if a.ev > end { break; }
                if a.ev >= from && (change || a.way != Way::Read) && self.meets(of, a.of, if a.way == Way::Set { Depth::Shallow } else { Depth::Deep }) { return true; }
                at = a.next;
            }
        }
        false
    }

    // ------------------------------------------------------------ places
    /// `borrow_conflicts_with_place`: does something that needs `a` meet the borrow of place `b`? Two elements by an index may be the same.
    pub fn meets(&self, b: u32, a: u32, depth: Depth) -> bool {
        if a == b { return true; }
        if self.root(a) != self.root(b) { return false; }
        let (mut x, mut y) = (vec![], vec![]);
        for (l, mut n) in [(&mut x, b), (&mut y, a)] { while self.nodes[n as usize].par != NONE { l.push(n); n = self.nodes[n as usize].par; } }
        while let (Some(p), Some(q)) = (x.last().copied(), y.last().copied()) {
            if p != q { match self.apart(p, q) { Some(true) => return false, Some(false) => return true, None => {} } }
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
                El::Field(f) if f & PART == 0 && depth == Depth::Drop && up != NONE && mods(up) == 0 && self.g.adt(up).is_some_and(|a| a.drop != 0) => return true,
                _ => {}
            }
        }
        true
    }
    /// Two different steps from the same place. `Some(true)`: to places that have nothing in common, `Some(false)`: to one memory in any case.
    fn apart(&self, p: u32, q: u32) -> Option<bool> {
        let (x, y) = (&self.nodes[p as usize], &self.nodes[q as usize]);
        let range = |e: El| match e { El::At(i) if i & 1 == 0 => Some((i / 2, i / 2 + 1)), El::Rest(i) => Some(self.fx.tl.ranges[i as usize]), _ => None };
        match (x.el, y.el) {
            (El::Field(f), El::Field(_)) => {
                let up = self.ty(x.par);
                Some(!(f & PART == 0 && up != NONE && mods(up) == 0 && self.g.adt(up).is_some_and(|a| a.repr & crate::attr::UNION != 0)))
            }
            // By the start and by the end: two parts of one pattern.
            (El::At(i), El::At(j)) => (i != j).then_some(true),
            (El::At(_) | El::Rest(_), El::At(_) | El::Rest(_)) => { let (Some(a), Some(b)) = (range(x.el), range(y.el)) else { return Some(true) }; (a.0 >= b.1 || b.0 >= a.1).then_some(true) }
            _ => None,
        }
    }
}
