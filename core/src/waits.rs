//! What one thread makes and others wait for, and who waits for whom: so that no circle of threads waits for ever.
//!
//! - `Slot`: a value that whoever needs it first makes, such as the IR of a fn of another crate. The slot says who that
//!   is. What is made may need other slots. Is a thread about to wait for one that waits for it in the end, or for
//!   itself, `Circle` comes back: then what is being made needs itself, and one thread alone would find the same.
//! - `Constants`: the right to evaluate constants, which one thread has at a time. A thread that has it may come to a
//!   slot that another one fills which needs a constant for that. As long as the first waits for the second, the second
//!   borrows the right: it does what the first would do if it filled the slot itself, in the middle of its constant.
//!   All others wait until the right is given back. So a wait for it is never part of a circle.
//!
//! Only who has to wait looks at the list, and that is rare.
use crate::told::ToldRef;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::{Condvar, Mutex, MutexGuard};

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
