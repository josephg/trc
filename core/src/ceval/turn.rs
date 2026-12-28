//! Whose turn it is. One thread at a time evaluates the constants and statics of the program; what it evaluates may
//! need others, and bodies that other threads read: `waits.rs` says what happens then. Instances any thread may
//! evaluate at any time, see `inst`.
use super::*;
use std::cell::{Cell, RefCell};

/// What a thread is at.
struct Work {
    /// Is it its turn?
    is_on: Cell<bool>,
    /// The constants that it is evaluating and whose types it has read. In `G::consts` nothing may change that others
    /// read meanwhile, not for a moment either.
    typed: RefCell<Vec<ConstId>>,
    /// The instances that it is evaluating, the innermost last.
    instances: RefCell<Vec<(ConstId, Ty)>>,
    /// Statics are to get their values when it evaluates nothing any more.
    owes_statics: Cell<bool>,
}
thread_local! {
    static WORK: Work = const {
        Work {
            is_on: Cell::new(false),
            typed: RefCell::new(vec![]),
            instances: RefCell::new(vec![]),
            owes_statics: Cell::new(false),
        }
    };
}

/// It is the turn of this thread as long as it has this.
pub(super) struct Turn(#[allow(dead_code)] crate::waits::Constants);
impl Drop for Turn {
    fn drop(&mut self) {
        WORK.with(|w| w.is_on.set(false));
    }
}
/// Waits for its turn, unless this thread has it already.
pub(super) fn take() -> Option<Turn> {
    if is_on() {
        return None;
    }
    let lock = crate::waits::Constants::take();
    WORK.with(|w| w.is_on.set(true));
    crate::jitter::point("constants");
    Some(Turn(lock))
}
fn is_on() -> bool {
    WORK.with(|w| w.is_on.get())
}

/// Evaluates something in its turn, and the statics whose addresses it took when nothing is being evaluated any more:
/// they may read what it was.
pub(super) fn outer<R>(g: &G, f: impl FnOnce() -> R) -> R {
    let turn = take();
    let r = f();
    // Before that is known, types are being laid out that they may need. `all` comes later.
    if turn.is_some() && g.ready.peek() == 3 {
        if depth() == 0 {
            settle(g);
        } else {
            owe_statics();
        }
    }
    r
}
/// Gives a value to all statics that were only declared so far.
pub(super) fn settle(g: &G) {
    loop {
        let declared = std::mem::take(&mut *g.declared.lock().unwrap());
        if declared.is_empty() {
            return;
        }
        for c in declared {
            need(g, c);
        }
    }
}
/// After constants in a body were read that nobody evaluates yet: see `outer`.
pub fn later(g: &G) {
    if !g.declared.lock().unwrap().is_empty() {
        outer(g, || ());
    }
}
/// `later`, as soon as this thread evaluates no instance any more.
pub(super) fn owe_statics() {
    WORK.with(|w| w.owes_statics.set(true));
}
pub(super) fn pay_statics(g: &G) {
    if depth() == 0 && WORK.with(|w| w.owes_statics.replace(false)) {
        later(g);
    }
}

/// Is this thread evaluating const `c`?
pub fn active(g: &G, c: ConstId) -> bool {
    is_on() && g.consts[c].state.get() == ValueIs::Evaluating
}
/// Is it, and does it know the type? A closure in there may name it.
pub fn within(g: &G, c: ConstId) -> bool {
    active(g, c) && WORK.with(|w| w.typed.borrow().contains(&c))
}
/// Const `.0` is being evaluated.
pub(super) struct Typed(ConstId);
impl Typed {
    pub fn not_yet(c: ConstId) -> Typed {
        Typed(c)
    }
    /// Now its type is known.
    pub fn known(&self) {
        WORK.with(|w| w.typed.borrow_mut().push(self.0));
    }
}
impl Drop for Typed {
    fn drop(&mut self) {
        WORK.with(|w| w.typed.borrow_mut().retain(|c| *c != self.0));
    }
}

/// How many instances this thread is evaluating, each for the one before.
pub(super) fn depth() -> usize {
    WORK.with(|w| w.instances.borrow().len())
}
/// The innermost instance is being evaluated.
pub(super) struct Instance(());
impl Instance {
    /// None if it is among those already: it needs itself.
    pub fn begin(c: ConstId, args: Ty) -> Option<Instance> {
        WORK.with(|w| {
            let mut all = w.instances.borrow_mut();
            (!all.contains(&(c, args))).then(|| {
                all.push((c, args));
                Instance(())
            })
        })
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        WORK.with(|w| w.instances.borrow_mut().pop());
    }
}
