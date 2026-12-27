//! Which bodies need no graph, by one look at their trail: nothing is touched after it was moved, or before it has a
//! value, and all that is changed may be. The look takes the ways apart that the arms of `if` and `match` are, and
//! nothing else: in doubt the body is one for `graph.rs`.
use super::{graph::*, trail::*, *};

/// What may have no value. More than so many places are not looked at one by one.
const MANY: usize = 32;

/// A branching, a loop, a block that can be left, or the right side of `&&`.
#[derive(Clone, Copy)]
struct Frame {
    /// How long `Ways::gone` was where its arms part, and `Ways::aside`.
    base: u32,
    aside: u32,
    /// `Ways::fence` outside of it.
    fence: u32,
    /// Something was left with `break` in it: what an arm moved counts even if nothing goes on from its end.
    left: bool,
}
#[derive(Default)]
pub struct Ways {
    /// The places that may have no value here.
    gone: Vec<u32>,
    /// Those of the arms that are done.
    aside: Vec<u32>,
    frames: Vec<Frame>,
    /// Per loop the first place that begins in it.
    loops: Vec<u32>,
    /// What is in `gone` before this may still be gone after it got a value: that was in one way of several.
    fence: u32,
    /// Nothing goes on from here.
    dead: bool,
    guard: bool,
}
impl Ways {
    fn clear(&mut self) {
        self.gone.clear();
        self.aside.clear();
        self.frames.clear();
        self.loops.clear();
        (self.fence, self.dead, self.guard) = (0, false, false);
    }
    fn enter(&mut self) {
        let base = self.gone.len() as u32;
        self.frames
            .push(Frame { base, aside: self.aside.len() as u32, fence: self.fence, left: false });
        (self.fence, self.dead) = (base, false);
    }
    /// An arm ends.
    fn arm(&mut self) -> bool {
        let Some(f) = self.frames.last() else { return false };
        if !self.dead || f.left {
            self.aside.extend_from_slice(&self.gone[f.base as usize..]);
        }
        self.gone.truncate(f.base as usize);
        (self.fence, self.dead) = (f.base, false);
        true
    }
    /// The last one does: what any of them moved is gone.
    fn join(&mut self) -> bool {
        if !self.arm() {
            return false;
        }
        let from = self.frames.last().unwrap().aside as usize;
        self.gone.extend(self.aside.drain(from..));
        self.leave()
    }
    fn leave(&mut self) -> bool {
        let Some(f) = self.frames.pop() else { return false };
        // Nothing in it has given a value to what was gone before it.
        (self.fence, self.dead) = (f.fence, false);
        true
    }
    /// One of several ways goes elsewhere from here: what is gone now is gone there, whatever gives it a value later.
    fn part(&mut self) {
        self.fence = self.gone.len() as u32;
        self.dead = false;
    }
    /// To the end of a loop or a block.
    fn exit(&mut self) {
        self.part();
        for f in &mut self.frames {
            (f.left, f.fence) = (true, f.base);
        }
    }
}

impl Maker<'_, '_> {
    /// Is there surely no error about what is moved, set or changed? On the same way through the trail `quiet` is
    /// found, and what `short.rs` has to look at.
    pub fn straight(&mut self) -> bool {
        if self.fx.tl.clos != 0 {
            return false;
        }
        self.w.ways.clear();
        let l = std::mem::take(&mut self.fx.tl.l);
        let mut k = self.w.look.take().unwrap_or_default();
        k.short.clear();
        let (mut r, mut quiet, mut generic) = (!self.parts(), false, false);
        if self.fx.cur != NONE {
            let f = &self.g.fns[self.fx.cur as usize];
            (quiet, generic) = (f.opaques == 0 && !self.asks, f.np != 0);
        }
        let mut on = self.g.nll;
        for (i, e) in l.iter().enumerate() {
            r = r && self.steps(e);
            let i = i as u32;
            // Before the first loan nothing can conflict with one, but in a loop, whose next round comes after it.
            let read = on || !k.short.loops.is_empty();
            match e.k {
                K::Use | K::Look | K::Test | K::Ref | K::Mut | K::Set | K::Change => {
                    if read {
                        let x = &self.nodes[self.root(e.node) as usize];
                        if x.lent || x.way & (LIVING | OPENS) != 0 {
                            k.short.events.push(i);
                        }
                    }
                }
                K::Give => {
                    quiet = quiet && self.asks_not(e, generic);
                    // The ends of numbers and the like say nothing.
                    if read
                        && (self.asks
                            || e.ty == NONE
                            || e.node == NONE
                            || self.holds(e.ty)
                            || self.holds(self.root(e.ty))
                            || self.holds(self.root(e.node))
                            || matches!(self.nodes[self.root(e.node) as usize].el, El::Static))
                    {
                        k.short.events.push(i);
                    }
                }
                K::Call => {
                    quiet = quiet && self.asks_not(e, generic);
                    // What the text says of its lifetimes is so all the time, as in `Told`.
                    let said = self.fx.tl.calls[e.node as usize].said != 0;
                    on |= said;
                    if read || said {
                        k.short.events.push(i);
                    }
                }
                // What a type says is so all the time.
                K::Told => {
                    quiet = quiet && self.asks_not(e, generic);
                    on = true;
                    k.short.events.push(i);
                }
                K::Lend | K::Bind => {
                    let made = e.k == K::Lend || e.x & !OF_PARAM != 0;
                    on |= made;
                    k.short.some |= made;
                    if made || read {
                        k.short.events.push(i);
                    }
                }
                K::Item | K::Dead | K::Guard | K::GuardEnd => {
                    if read {
                        k.short.events.push(i);
                    }
                }
                K::Loop => k.short.enter(i, e.node),
                K::Back => {
                    k.short.leave(i);
                    if !on && k.short.loops.is_empty() {
                        k.short.clear();
                    }
                }
                _ => {}
            }
        }
        self.quiet = quiet;
        self.w.look = Some(k);
        self.fx.tl.l = l;
        r && !self.g.full
    }
    fn steps(&mut self, e: &Ev) -> bool {
        let n = e.node;
        match e.k {
            K::Use => {
                if self.moves(n) {
                    self.goes(n)
                } else {
                    self.touched(n)
                }
            }
            K::Look | K::Test | K::Ref => self.touched(n),
            K::Mut => self.touched(n) && self.may_change(n),
            K::Set => self.gets(n) && self.may_change(n),
            K::Change => self.touched(n) && self.may_change(n),
            K::Bind => match (e.x & !OF_PARAM) as u32 {
                REF => self.touched(e.ty),
                MUTREF => self.touched(e.ty) && self.may_change(e.ty),
                _ => {
                    if self.moves(e.ty) {
                        self.goes(e.ty)
                    } else {
                        self.touched(e.ty)
                    }
                }
            },
            K::Unset => {
                self.begone(n);
                true
            }
            K::Ends => {
                let t = self.full(e.ty);
                self.w.ways.dead |= t != NONE && self.fx.valueless(t);
                true
            }
            K::Stop => {
                self.w.ways.dead = true;
                true
            }
            K::Break | K::May => {
                self.w.ways.exit();
                true
            }
            K::Continue => {
                self.w.ways.dead = true;
                true
            }
            K::If | K::Match | K::Else | K::Block | K::Logic => {
                self.w.ways.enter();
                true
            }
            K::Loop => {
                self.w.ways.loops.push(n);
                self.w.ways.enter();
                true
            }
            K::Back => {
                self.w.ways.loops.pop();
                self.w.ways.leave()
            }
            K::Exit | K::LogicEnd => self.w.ways.leave(),
            K::Arm => self.w.ways.arm(),
            K::Join => self.w.ways.join(),
            K::Fails | K::While | K::Alts | K::Alt | K::AltEnd => {
                self.w.ways.part();
                true
            }
            K::Guard => {
                self.w.ways.guard = true;
                true
            }
            K::GuardEnd => {
                self.w.ways.guard = false;
                self.w.ways.part();
                true
            }
            K::Closure | K::ClosureEnd => false,
            K::Scrut
            | K::Let
            | K::Param
            | K::Not
            | K::Give
            | K::Lend
            | K::Call
            | K::Told
            | K::Item
            | K::Dead
            | K::Nothing => true,
        }
    }
    fn begone(&mut self, n: u32) {
        let r = self.nodes[n as usize].root;
        self.nodes[r as usize].way |= GONE;
        self.w.ways.gone.push(n);
    }
    /// Is there a value at the place `n`?
    fn touched(&self, n: u32) -> bool {
        // An own `Deref` or `Index` asks for all of what it is of.
        let n = if self.nodes[n as usize].over { self.lent(n).0 } else { n };
        let x = &self.nodes[n as usize];
        if self.nodes[x.root as usize].way & GONE == 0 {
            return true;
        }
        x.way & UNION == 0
            && self.w.ways.gone.len() <= MANY
            && !self.w.ways.gone.iter().any(|m| self.is_in(*m, n) || self.is_in(n, *m))
    }
    /// The place `n` is moved.
    fn goes(&mut self, n: u32) -> bool {
        let x = self.nodes[n as usize];
        if self.w.ways.guard || x.way & MINE == 0 || x.way & UNION != 0 || !self.touched(n) {
            return false;
        }
        // A value without a name cannot be used again.
        if !matches!(self.nodes[x.root as usize].el, El::Var(_) | El::Value) {
            return true;
        }
        // The next round of a loop would find nothing.
        if self.w.ways.loops.last().is_some_and(|l| x.root < *l) {
            return false;
        }
        self.begone(n);
        true
    }
    /// The place `n` gets a value.
    fn gets(&mut self, n: u32) -> bool {
        let x = self.nodes[n as usize];
        if self.nodes[x.root as usize].way & GONE == 0 {
            return true;
        }
        if x.over {
            return self.touched(n);
        }
        let (mut i, from) = (0, self.w.ways.fence as usize);
        while i < self.w.ways.gone.len() {
            let m = self.w.ways.gone[i];
            if self.is_in(m, n) && i >= from {
                self.w.ways.gone.remove(i);
                continue;
            }
            if self.is_in(m, n) || self.is_in(n, m) {
                return false;
            }
            i += 1;
        }
        true
    }
    fn may_change(&mut self, n: u32) -> bool {
        if self.w.ways.guard {
            return false;
        }
        let n = if self.nodes[n as usize].way & UNION != 0 {
            self.union_of(n)
        } else {
            n
        };
        if !self.nodes[n as usize].over {
            return self.frozen(n).is_none();
        }
        let (base, read) = self.lent(n);
        read || self.frozen(base).is_none()
    }
}
