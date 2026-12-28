//! A value that whoever needs it first makes, such as the IR of a fn of another crate, and a table of such places.
//!
//! What is made may need other slots. Is a thread about to wait for one that waits for it in the end, `Got::Circle`
//! comes back (`waits.rs`). The slot owns the value, and all others borrow it: with several threads, to count owners
//! of a value that all of them read takes forty times as long as the look at it.
//!
//! Within a build a value never changes. An edit makes some of them wrong: `renew` begins a new slot in place of the
//! old one, and `clean` drops what was there before. That needs `&mut`, so nobody can still read it.
use crate::waits::{made, me, wait};
use std::sync::{
    atomic::{AtomicU32, Ordering::*},
    OnceLock,
};

pub struct Slot<T> {
    value: OnceLock<T>,
    /// The thread that makes it now, or `NOBODY`, or `FAILED`.
    maker: AtomicU32,
    /// The one that counts, if this one does not any more.
    newer: OnceLock<Box<Slot<T>>>,
}
/// `waits::me` counts from 1.
const NOBODY: u32 = 0;
/// That did not work, and will not.
const FAILED: u32 = u32::MAX;

pub enum Got<'a, T> {
    There(&'a T),
    /// Whoever tried has told the error.
    Failed,
    /// It is needed to make itself.
    Circle,
}
/// What becomes of a slot whose maker gives up.
#[derive(Clone, Copy)]
pub enum Otherwise {
    /// The next one who asks may try.
    Empty,
    Failed,
}

/// The slot is for this thread to fill. If it does not, or unwinds, that is noted when this is dropped, so nobody waits
/// for ever.
pub struct Claim<'a, T> {
    slot: &'a Slot<T>,
    then: u32,
}
impl<'a, T> Claim<'a, T> {
    pub fn fill(mut self, value: T) -> &'a T {
        self.then = NOBODY;
        // Only who has the claim fills it, and there is none for a slot that is full.
        self.slot.value.get_or_init(|| value)
    }
}
impl<T> Drop for Claim<'_, T> {
    fn drop(&mut self) {
        self.slot.maker.store(self.then, Release);
        made(self.slot.what());
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot { value: OnceLock::new(), maker: AtomicU32::new(NOBODY), newer: OnceLock::new() }
    }
}
impl<T> Slot<T> {
    fn newest(&self) -> &Self {
        let mut slot = self;
        while let Some(newer) = slot.newer.get() {
            slot = newer;
        }
        slot
    }
    /// What is in it now.
    pub fn now(&self) -> Option<&T> {
        self.newest().value.get()
    }
    /// What is in it. If nothing is, `make` fills it.
    pub fn get(&self, otherwise: Otherwise, make: impl FnOnce() -> T) -> Got<'_, T> {
        let slot = self.newest();
        loop {
            if let Some(x) = slot.value.get() {
                return Got::There(x);
            }
            if slot.maker.load(Acquire) == FAILED {
                return Got::Failed;
            }
            if let Some(claim) = slot.claim(NOBODY, otherwise) {
                return Got::There(claim.fill(make()));
            }
            if wait(slot.what(), || slot.maker()).is_err() {
                return Got::Circle;
            }
        }
    }
    /// For who has to fill it now if nobody does or did: also if that has failed.
    pub fn claim_again(&self) -> Option<Claim<'_, T>> {
        let slot = self.newest();
        slot.claim(NOBODY, Otherwise::Failed)
            .or_else(|| slot.claim(FAILED, Otherwise::Failed))
    }
    /// What is in it does not hold any more, or that it has failed: it is empty for all who ask from now on. Between
    /// builds.
    pub fn renew(&self) {
        let slot = self.newest();
        debug_assert!(slot.maker().is_none());
        if slot.value.get().is_some() || slot.maker.load(Acquire) == FAILED {
            slot.newer.get_or_init(Box::default);
        }
    }
    /// Drops what does not hold any more.
    pub fn clean(&mut self) {
        while let Some(newer) = self.newer.take() {
            *self = *newer;
        }
    }
    fn claim(&self, from: u32, otherwise: Otherwise) -> Option<Claim<'_, T>> {
        self.maker.compare_exchange(from, me(), Acquire, Relaxed).ok()?;
        if self.value.get().is_some() {
            // It was filled since the caller has looked.
            self.maker.store(NOBODY, Release);
            made(self.what());
            return None;
        }
        let then = match otherwise {
            Otherwise::Empty => NOBODY,
            Otherwise::Failed => FAILED,
        };
        let claim = Claim { slot: self, then };
        crate::jitter::point("fills a slot");
        Some(claim)
    }
    fn maker(&self) -> Option<u32> {
        Some(self.maker.load(Acquire)).filter(|m| !matches!(*m, NOBODY | FAILED))
    }
    /// Tells it from everything else that a thread may wait for.
    fn what(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}

/// A table with a place for each number up to a limit, of which few are used, in stretches. A stretch gets memory when
/// somebody asks for a place in it.
pub struct Sparse<T> {
    pages: Box<[OnceLock<Box<[T]>>]>,
}
const PAGE: usize = 1 << 10;
impl<T: Default> Sparse<T> {
    pub fn new(limit: usize) -> Self {
        Sparse { pages: (0..limit.div_ceil(PAGE)).map(|_| OnceLock::new()).collect() }
    }
    pub fn at(&self, i: u32) -> &T {
        let i = i as usize;
        let page = self.pages[i / PAGE].get_or_init(|| (0..PAGE).map(|_| T::default()).collect());
        &page[i % PAGE]
    }
    /// All places in stretches that were ever used.
    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.pages
            .iter_mut()
            .filter_map(OnceLock::get_mut)
            .flat_map(|page| page.iter_mut())
    }
    /// The place of `i`, if its stretch was ever used.
    pub fn get(&self, i: u32) -> Option<&T> {
        let i = i as usize;
        self.pages.get(i / PAGE)?.get().map(|page| &page[i % PAGE])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn many_threads_make_it_once() {
        let (slots, made) = (Sparse::<Slot<u32>>::new(5000), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for i in 0..5000 {
                        let make = || {
                            made.fetch_add(1, Relaxed);
                            i * 3
                        };
                        assert!(matches!(slots.at(i).get(Otherwise::Failed, make), Got::There(x) if *x == i * 3));
                    }
                });
            }
        });
        assert_eq!(made.load(Relaxed), 5000);
    }
    #[test]
    fn a_failure_is_remembered_or_not() {
        let fails = |s: &Slot<u32>, o| {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                s.get(o, || panic!("no"));
            }));
            assert!(r.is_err());
        };
        let (a, b) = (Slot::default(), Slot::default());
        fails(&a, Otherwise::Failed);
        fails(&b, Otherwise::Empty);
        assert!(matches!(a.get(Otherwise::Failed, || 1), Got::Failed));
        assert!(matches!(b.get(Otherwise::Failed, || 1), Got::There(1)));
        assert_eq!(a.claim_again().unwrap().fill(2), &2);
        assert_eq!(a.now(), Some(&2));
        assert!(a.claim_again().is_none());
    }
    #[test]
    fn what_needs_itself_is_a_circle() {
        let s = Slot::<u32>::default();
        s.get(Otherwise::Empty, || {
            assert!(matches!(s.get(Otherwise::Empty, || 1), Got::Circle));
            2
        });
        assert_eq!(s.now(), Some(&2));
    }
    #[test]
    fn an_old_value_goes_when_nobody_can_read_it() {
        let value = std::sync::Arc::new(());
        let mut slots = Sparse::<Slot<std::sync::Arc<()>>>::new(10);
        let there = |s: &Sparse<Slot<_>>| s.at(7).now().is_some();
        slots.at(7).get(Otherwise::Failed, || value.clone());
        let old = slots.at(7).now().unwrap();
        slots.at(7).renew();
        slots.at(7).renew();
        assert!(!there(&slots) && std::sync::Arc::strong_count(old) == 2);
        slots.at(7).get(Otherwise::Failed, || value.clone());
        slots.all_mut().for_each(Slot::clean);
        assert!(there(&slots) && std::sync::Arc::strong_count(&value) == 2);
    }
}
