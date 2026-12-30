//! What one thread makes and others wait for, and who waits for whom: so that no circle of threads waits for ever.
//!
//! - `Slot`: a value that whoever needs it first makes, such as the IR of a fn of another crate. The slot says who that
//!   is. What is made may need other slots. Is a thread about to wait for one that waits for it in the end, or for
//!   itself, `Circle` comes back: then what is being made needs itself, and one thread alone would find the same.
//! - `Once`: the same for a value that is owned, in place of `OnceLock`, which tells nobody who waits. Every value whose
//!   making may need a constant is one of these two: else a thread that evaluates constants sleeps until the value is
//!   there, and who makes it until he may evaluate a constant. That was so with the rows of `door/table.rs`.
//! - `Constants`: the right to evaluate constants, which one thread has at a time. A thread that has it may come to a
//!   slot that another one fills which needs a constant for that. As long as the first waits for the second, the second
//!   borrows the right: it does what the first would do if it filled the slot itself, in the middle of its constant.
//!   All others wait until the right is given back. So a wait for it is never part of a circle.
//!
//! Only who has to wait looks at the list, and that is rare.
use crate::told::ToldRef;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

struct Waiting {
    who: u32,
    whom: u32,
    /// What it waits for, see `wait`.
    what: usize,
}
struct Waits {
    /// Threads that wait for something that another one makes. Who has made it strikes them out before he does anything
    /// else: so what is in this list is always so.
    waiting: Vec<Waiting>,
    /// Who evaluates constants, and who has borrowed that, one from the other. The last one has it now.
    constants: Vec<u32>,
    /// How many threads sleep until something here changes.
    sleeping: u32,
}
static WAITS: Mutex<Waits> = Mutex::new(Waits { waiting: vec![], constants: vec![], sleeping: 0 });
/// Something in it has changed that a sleeping thread waits for. There are never more than a few.
static CHANGED: Condvar = Condvar::new();

fn waits() -> MutexGuard<'static, Waits> {
    // Nothing that can fail happens while it is held.
    WAITS.lock().unwrap_or_else(|e| e.into_inner())
}
fn sleep(mut w: MutexGuard<'static, Waits>) -> MutexGuard<'static, Waits> {
    w.sleeping += 1;
    w = CHANGED.wait_timeout(w, Patience::NAP).unwrap_or_else(|e| e.into_inner()).0;
    w.sleeping -= 1;
    w
}

/// How long a thread has waited for another one. No wait lasts longer than what the other one has to do: in a build
/// with debug assertions one that does ends the process and says what is waited for, where else it would hang.
pub struct Patience(std::time::Instant);
impl Patience {
    /// Who sleeps looks again after this time.
    pub const NAP: std::time::Duration = std::time::Duration::from_secs(5);
    /// Shorter than the time that tests give a compiler, and long on a busy machine.
    const LONGEST: u64 = 90;
    pub fn new() -> Patience {
        Patience(std::time::Instant::now())
    }
    #[inline]
    pub fn spent(&self, what: impl FnOnce() -> String) {
        if cfg!(debug_assertions) && self.0.elapsed().as_secs() >= Self::LONGEST {
            eprintln!("error: internal compiler error: thread {} has waited {} s for {}", me(), Self::LONGEST, what());
            std::process::exit(70);
        }
    }
}

/// The number of this thread, from 1 on.
pub fn me() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    thread_local!(static ME: Cell<u32> = const { Cell::new(0) });
    if ME.get() == 0 {
        ME.set(NEXT.fetch_add(1, Relaxed));
    }
    ME.get()
}

impl Waits {
    /// Wakes those that sleep. A call of the system, so not if there are none.
    fn changed(&self) {
        if self.sleeping != 0 {
            CHANGED.notify_all();
        }
    }
    /// Who waits for whom, for `Patience`.
    fn told(&self) -> String {
        let l: Vec<String> = self.waiting.iter().map(|x| format!("{} waits for {}", x.who, x.whom)).collect();
        format!("{}; constants: {:?}", l.join(", "), self.constants)
    }
    /// Does thread `by` wait for this one, or is it this one? The way ends, as nobody enters a circle.
    fn lead_to_me(&self, mut by: u32) -> bool {
        while by != me() {
            let Some(x) = self.waiting.iter().find(|x| x.who == by) else {
                return false;
            };
            by = x.whom;
        }
        true
    }
}

/// What is needed waits for this thread.
pub struct Circle;

/// Waits as long as `maker` names a thread that makes `what`: the address of a slot, or another number that no address
/// is. That thread calls `made` when `maker` does not name it any more. (`maker` may take a lock, but not one under
/// which anything here is called.)
pub fn wait(what: usize, maker: impl Fn() -> Option<u32>) -> Result<(), Circle> {
    // Most are nearly done, and to sleep and wake up takes longer.
    for _ in 0..1000 {
        if maker().is_none() {
            return Ok(());
        }
        std::hint::spin_loop();
    }
    let patience = Patience::new();
    let mut w = waits();
    while let Some(whom) = maker() {
        if w.lead_to_me(whom) {
            return Err(Circle);
        }
        w.waiting.push(Waiting { who: me(), whom, what });
        // Somebody may borrow the constants now.
        w.changed();
        while w.waiting.iter().any(|x| x.who == me()) {
            w = sleep(w);
            patience.spent(|| format!("what {whom} makes; {}", w.told()));
        }
    }
    Ok(())
}
/// This thread has made `what`, or has given it up.
pub fn made(what: usize) {
    let mut w = waits();
    let n = w.waiting.len();
    w.waiting.retain(|x| x.what != what);
    if w.waiting.len() != n {
        w.changed();
    }
}

/// The right to evaluate constants, until this is dropped.
pub struct Constants(());
impl Constants {
    /// Not for a thread that has it.
    pub fn take() -> Constants {
        let patience = Patience::new();
        let mut w = waits();
        while w.constants.last().is_some_and(|by| !w.lead_to_me(*by)) {
            w = sleep(w);
            patience.spent(|| format!("the right to evaluate constants; {}", w.told()));
        }
        w.constants.push(me());
        Constants(())
    }
}
impl Drop for Constants {
    fn drop(&mut self) {
        let mut w = waits();
        // Who has lent it waits until this thread is done with more than the constant.
        let by = w.constants.pop();
        debug_assert_eq!(by, Some(me()));
        w.changed();
    }
}

/// A value that stays for good and one thread makes.
pub struct Slot<T: 'static> {
    value: ToldRef<T>,
    /// Who makes it, by `me`, or `EMPTY`, `FAILED` or `FULL`.
    state: AtomicU32,
}
impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot { value: ToldRef::NOTHING, state: AtomicU32::new(EMPTY) }
    }
}
crate::zeroed! { Slot<T> { value state } }
const EMPTY: u32 = 0;
/// That did not work, and will not.
const FAILED: u32 = u32::MAX;
/// The value is there, since before this was.
const FULL: u32 = u32::MAX - 1;
pub enum Filled<T: 'static> {
    There(&'static T),
    /// Whoever made it has told the error.
    Failed,
    Circle,
}
/// The slot is for this thread to fill. If it does not, or unwinds, that is noted when this is dropped, so nobody waits
/// for ever.
pub struct Claim<'a, T: 'static> {
    slot: &'a Slot<T>,
    /// The state that it leaves behind.
    then: u32,
}
impl<T> Claim<'_, T> {
    pub fn fill(mut self, value: &'static T) {
        self.slot.value.set(value);
        self.then = FULL;
    }
}
impl<T> Drop for Claim<'_, T> {
    fn drop(&mut self) {
        self.slot.state.store(self.then, Release);
        made(self.slot.what());
    }
}
impl<T> Slot<T> {
    /// What is in it; if nothing is, `make` fills it. If that unwinds it is empty again, or `FAILED` if `once`.
    pub fn get(&self, once: bool, make: impl FnOnce() -> &'static T) -> Filled<T> {
        loop {
            if let Some(x) = self.now() {
                return Filled::There(x);
            }
            if self.state.load(Acquire) == FAILED {
                return Filled::Failed;
            }
            if let Some(claim) = self.claim(EMPTY, if once { FAILED } else { EMPTY }) {
                let made = make();
                claim.fill(made);
                return Filled::There(made);
            }
            if wait(self.what(), || self.maker()).is_err() {
                return Filled::Circle;
            }
        }
    }
    /// For who has to fill it unless that is done: also if somebody has failed, who tells nobody why. So it waits for
    /// one who is just at it.
    pub fn claim_again(&self) -> Option<Claim<'_, T>> {
        loop {
            if let Some(claim) = self.claim(EMPTY, FAILED).or_else(|| self.claim(FAILED, FAILED)) {
                return Some(claim);
            }
            if self.state.load(Acquire) == FULL || wait(self.what(), || self.maker()).is_err() {
                return None;
            }
        }
    }
    fn claim(&self, from: u32, otherwise: u32) -> Option<Claim<'_, T>> {
        self.state.compare_exchange(from, me(), Acquire, Relaxed).ok()?;
        let claim = Claim { slot: self, then: otherwise };
        crate::jitter::point("fills a slot");
        Some(claim)
    }
    /// What is in it now.
    pub fn now(&self) -> Option<&'static T> {
        self.value.get()
    }
    /// Puts `value` in it, where one thread makes it alone, or in place of the same.
    pub fn put(&self, value: &'static T) {
        self.value.set(value);
        self.state.store(FULL, Release);
    }
    /// Empties it, between builds.
    pub fn clear(&self) {
        self.value.forget();
        self.state.store(EMPTY, Release);
    }
    fn what(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
    fn maker(&self) -> Option<u32> {
        Some(self.state.load(Acquire)).filter(|state| !matches!(*state, EMPTY | FAILED | FULL))
    }
}

/// A value that one thread makes when somebody first asks for it.
pub struct Once<T> {
    value: OnceLock<T>,
    /// Who makes it, by `me`, or 0; with `IS_AWAITED` if others wait for that.
    maker: AtomicU32,
}
const IS_AWAITED: u32 = 1 << 31;
/// This thread makes a value. If it unwinds, another one may try.
struct Making<'a>(&'a AtomicU32);
impl Drop for Making<'_> {
    fn drop(&mut self) {
        // The list of who waits is one for all threads: only who has to looks at it.
        if self.0.swap(0, AcqRel) & IS_AWAITED != 0 {
            made(std::ptr::from_ref(self.0).addr());
        }
    }
}
impl<T> Default for Once<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T> Once<T> {
    pub const fn new() -> Self {
        Once { value: OnceLock::new(), maker: AtomicU32::new(0) }
    }
    #[inline]
    pub fn get(&self) -> Option<&T> {
        self.value.get()
    }
    /// The value, which `make` makes if it is not there. That may ask for others.
    ///  If in the end it needs this one, this thread makes it once more, within itself: what one thread alone would come
    /// to in the same place. Whoever reads something that may name itself says so there and ends that.
    pub fn get_or_make(&self, make: impl FnOnce() -> T) -> &T {
        loop {
            if let Some(value) = self.get() {
                return value;
            }
            if self.maker.compare_exchange(0, me(), Acquire, Relaxed).is_ok() {
                let _making = Making(&self.maker);
                // It may have been made since the look.
                if let Some(value) = self.get() {
                    return value;
                }
                crate::jitter::point("makes a row");
                let value = make();
                // Somebody within the same circle may have been first.
                return self.value.get_or_init(|| value);
            } else if wait(std::ptr::from_ref(&self.maker).addr(), || self.maker()).is_err() {
                let _within = Within::enter();
                let value = make();
                return self.value.get_or_init(|| value);
            }
        }
    }
    /// Who makes it now, who will then tell of it.
    fn maker(&self) -> Option<u32> {
        let awaited = |by: u32| (by != 0).then_some(by | IS_AWAITED);
        self.maker.try_update(AcqRel, Acquire, awaited).ok().map(|by| by & !IS_AWAITED)
    }
}
/// A value is being made within itself.
struct Within;
impl Within {
    /// More than any program needs, and few enough for the stack.
    const MOST: u32 = 50;
    fn enter() -> Within {
        DEPTH.set(DEPTH.get() + 1);
        assert!(DEPTH.get() <= Self::MOST, "something that is made when it is first asked for needs itself");
        Within
    }
}
impl Drop for Within {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
    }
}
thread_local!(static DEPTH: Cell<u32> = const { Cell::new(0) });

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc::channel, Barrier};

    /// So a build hung: one thread evaluated a constant and came to a row that another one was making, for which that
    /// one needed a constant, too.
    #[test]
    fn who_makes_a_value_borrows_the_constants_from_who_waits_for_it() {
        static ROW: Once<u32> = Once::new();
        let ((begun, has_begun), (taken, are_taken)) = (channel(), channel());
        let maker = std::thread::spawn(move || {
            *ROW.get_or_make(|| {
                begun.send(()).unwrap();
                are_taken.recv().unwrap();
                let _constants = Constants::take();
                7
            })
        });
        has_begun.recv().unwrap();
        let constants = Constants::take();
        taken.send(()).unwrap();
        assert_eq!(*ROW.get_or_make(|| unreachable!("another thread makes it")), 7);
        drop(constants);
        assert_eq!(maker.join().unwrap(), 7);
    }
    /// Two values that need each other, until whoever makes them says that it is enough.
    #[test]
    fn values_that_two_threads_make_for_each_other_come_to_an_end() {
        static BOTH: [Once<u32>; 2] = [Once::new(), Once::new()];
        static BEGUN: Barrier = Barrier::new(2);
        fn value(which: usize, depth: u32) -> u32 {
            *BOTH[which].get_or_make(|| {
                if depth == 0 {
                    BEGUN.wait();
                }
                if depth == 3 { 1 } else { value(1 - which, depth + 1) }
            })
        }
        let other = std::thread::spawn(|| value(1, 0));
        assert_eq!((value(0, 0), other.join().unwrap()), (1, 1));
    }
}
