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
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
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
    w = CHANGED.wait(w).unwrap_or_else(|e| e.into_inner());
    w.sleeping -= 1;
    w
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
        let mut w = waits();
        while w.constants.last().is_some_and(|by| !w.lead_to_me(*by)) {
            w = sleep(w);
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

/// A pointer that one thread makes, or 0. `FAILED`: that did not work, and will not. While somebody makes it: its
/// number, with a mark in the lowest bits that no pointer has.
#[derive(Default)]
#[repr(transparent)]
pub struct Slot(AtomicUsize);
const MAKER: usize = 1;
const FAILED: usize = 2;
/// Is there a pointer in a slot with this in it?
pub fn is_there(word: usize) -> bool {
    word != 0 && word & 3 == 0
}
pub enum Filled {
    There(usize),
    /// Whoever made it has told the error.
    Failed,
    Circle,
}
/// The slot is for this thread to fill. If it does not, or unwinds, that is noted when this is dropped, so nobody waits
/// for ever.
pub struct Claim<'a>(&'a Slot, usize);
impl Claim<'_> {
    pub fn fill(mut self, word: usize) {
        debug_assert!(is_there(word));
        self.1 = word;
    }
}
impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.0 .0.store(self.1, Release);
        made(self.0.what());
    }
}
impl Slot {
    /// The slot at `p`.
    ///
    /// # Safety
    /// `p` stays valid, and while threads share it, it is read and written only as a `Slot` or by atomic operations.
    pub unsafe fn at<'a>(p: *mut usize) -> &'a Slot {
        unsafe { &*(p as *const Slot) }
    }
    /// What is in it; if nothing is, `make` fills it. If that unwinds it is empty again, or `FAILED` if `once`.
    pub fn get(&self, once: bool, make: impl FnOnce() -> usize) -> Filled {
        loop {
            let word = self.0.load(Acquire);
            if is_there(word) {
                return Filled::There(word);
            }
            if word == FAILED {
                return Filled::Failed;
            }
            if let Some(claim) = self.claim(0, if once { FAILED } else { 0 }) {
                let made = make();
                claim.fill(made);
                return Filled::There(made);
            }
            if wait(self.what(), || self.maker()).is_err() {
                return Filled::Circle;
            }
        }
    }
    /// For who has to fill it now if nobody does or did: also if that has failed.
    pub fn claim_again(&self) -> Option<Claim<'_>> {
        self.claim(0, FAILED).or_else(|| self.claim(FAILED, FAILED))
    }
    fn claim(&self, from: usize, otherwise: usize) -> Option<Claim<'_>> {
        let mine = (me() as usize) << 2 | MAKER;
        self.0.compare_exchange(from, mine, Acquire, Relaxed).ok()?;
        let claim = Claim(self, otherwise);
        crate::jitter::point("fills a slot");
        Some(claim)
    }
    /// What is in it now.
    pub fn now(&self) -> Option<usize> {
        Some(self.0.load(Acquire)).filter(|word| is_there(*word))
    }
    fn what(&self) -> usize {
        self as *const Slot as usize
    }
    fn maker(&self) -> Option<u32> {
        let word = self.0.load(Acquire);
        (word & 3 == MAKER).then_some((word >> 2) as u32)
    }
}
