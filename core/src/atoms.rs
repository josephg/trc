//! `Words`: the tokens of all files and expansions, and what lies beside each of them. Threads fill parts of it at the
//! same time, each its own, and read what others have filled before.
use std::sync::atomic::{AtomicU32, Ordering::*};

#[derive(Clone, Copy, Default)]
pub struct Words(&'static [AtomicU32]);
impl Words {
    pub fn over(words: &'static [AtomicU32]) -> Words {
        Words(words)
    }
    /// Is there no such table for this program?
    #[inline]
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
    pub fn len(self) -> usize {
        self.0.len()
    }
    #[inline(always)]
    pub fn get(self, at: usize) -> u32 {
        self.0[at].load(Relaxed)
    }
    #[inline(always)]
    pub fn set(self, at: usize, word: u32) {
        self.0[at].store(word, Relaxed)
    }
    /// Those from `from` on, as another table.
    pub fn behind(self, from: usize) -> Words {
        Words(&self.0[from..])
    }
    pub fn atoms(self) -> &'static [AtomicU32] {
        self.0
    }
    /// `n` words that are written by now, to look at.
    #[inline]
    pub fn part(self, at: usize, n: usize) -> &'static [u32] {
        let l = &self.0[at..at + n];
        // SAFETY: who writes words does so before anybody is told where they are. Only one thread is left when some are
        // exchanged later, and then no one holds such a part.
        unsafe { std::slice::from_raw_parts(l.as_ptr() as *const u32, n) }
    }
    /// Room for `n` words that this thread has just taken for itself.
    #[allow(clippy::mut_from_ref)]
    pub fn room(self, at: usize, n: usize) -> &'static mut [u32] {
        let l = &self.0[at..at + n];
        // SAFETY: nobody else has been told of it. An atomic number may be written through a `&`.
        unsafe { std::slice::from_raw_parts_mut(l.as_ptr() as *mut u32, n) }
    }
    /// For what goes by addresses: images, and the hints for the memory.
    pub fn address(self) -> *mut u8 {
        self.0.as_ptr() as *mut u8
    }
}
#[test]
fn what_is_written_is_there() {
    let w = Words::over(crate::util::rows(64));
    w.room(8, 4).copy_from_slice(&[1, 2, 3, 4]);
    w.set(9, 7);
    assert_eq!((w.part(8, 4), w.get(12), w.behind(9).get(0)), (&[1, 7, 3, 4][..], 0, 7));
    assert!(Words::default().is_empty() && !w.is_empty() && w.len() == 64);
}
