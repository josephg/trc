//! Borrows that something conflicts with. `risky` is a short look at the trail that clears most bodies; for the others
//! a log is written, on which `solve` decides. What conflicts with what is as in `check_access_for_conflict` and
//! places_conflict.rs of rustc 1.100.1.
use super::{calm::*, graph::*, trail::*, *};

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
            && (matches!(self.g.itself(t), Some(Tk::Slice(_) | Tk::Array(..)))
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
    /// Are there lifetimes in the type of the place?
    pub(super) fn living(&self, n: u32) -> bool {
        self.nodes[n as usize].way & LIVING != 0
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
