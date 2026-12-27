//! `Words`: the tokens of all files and expansions, and what lies beside each of them. Threads fill parts of it at the
//! same time, each its own, and read what others have filled before.
use crate::memory::Stretch;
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
    pub fn address(self) -> usize {
        self.0.as_ptr() as usize
    }
    /// For what goes by bytes: images, and the hints for the memory.
    pub fn memory(self) -> Stretch {
        Stretch::over(crate::plain::bytes(self.0))
    }
}
/// All source text: that of files, and behind it what macros make. Whoever has taken a place in it writes that once,
/// before anybody is told of it, while others read what is elsewhere.
#[derive(Clone, Copy)]
pub struct Text(&'static [u8]);
impl std::ops::Deref for Text {
    type Target = [u8];
    #[inline(always)]
    fn deref(&self) -> &[u8] {
        self.0
    }
}
impl Text {
    /// Memory that may be written, but for what is there already.
    pub fn over(all: &'static [u8]) -> Text {
        Text(all)
    }
    pub fn whole(self) -> &'static [u8] {
        self.0
    }
    pub fn memory(self) -> Stretch {
        Stretch::over(self.0)
    }
    /// Room for `n` bytes that this thread has just taken for itself.
    #[allow(clippy::mut_from_ref)]
    pub fn room(self, at: usize, n: usize) -> &'static mut [u8] {
        let l = &self.0[at..at + n];
        // SAFETY: nobody else has been told of it, and the memory may be written, see `over`.
        unsafe { std::slice::from_raw_parts_mut(l.as_ptr().cast_mut(), n) }
    }
    pub fn put(self, at: usize, text: &[u8]) {
        self.room(at, text.len()).copy_from_slice(text);
    }
}
#[test]
fn what_is_written_is_there() {
    let w = Words::over(crate::memory::rows(64));
    w.room(8, 4).copy_from_slice(&[1, 2, 3, 4]);
    w.set(9, 7);
    assert_eq!((w.part(8, 4), w.get(12), w.behind(9).get(0)), (&[1, 7, 3, 4][..], 0, 7));
    assert!(Words::default().is_empty() && !w.is_empty() && w.len() == 64);
}
