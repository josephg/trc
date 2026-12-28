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
    /// What the `n` words from `at` on are.
    #[inline]
    pub fn part(self, at: usize, n: usize) -> impl Iterator<Item = u32> {
        self.room(at, n).iter().map(|word| word.load(Relaxed))
    }
    /// The `n` words from `at` on, for whoever fills them.
    #[inline]
    pub fn room(self, at: usize, n: usize) -> &'static [AtomicU32] {
        &self.0[at..at + n]
    }
    pub fn address(self) -> usize {
        self.0.as_ptr() as usize
    }
    /// For what goes by bytes: images, and the hints for the memory.
    pub fn memory(self) -> Stretch {
        Stretch::of_atoms(self.0)
    }
}
/// All source text: that of files, and behind it what macros make. Whoever has taken a place in it writes that once,
/// before anybody is told of it, while others read what is elsewhere.
#[derive(Clone, Copy)]
pub struct Text(Stretch);
impl std::ops::Deref for Text {
    type Target = [u8];
    #[inline(always)]
    fn deref(&self) -> &[u8] {
        self.0.part(0, self.0.len())
    }
}
impl Text {
    pub fn over(all: Stretch) -> Text {
        Text(all)
    }
    pub fn memory(self) -> Stretch {
        self.0
    }
    /// Room for `n` bytes that this thread has just taken for itself.
    pub fn room(self, at: usize, n: usize) -> &'static mut [u8] {
        self.0.cut(at, n).own()
    }
    pub fn put(self, at: usize, text: &[u8]) {
        self.0.put(at, text);
    }
}
#[test]
fn what_is_written_is_there() {
    let w = Words::over(crate::memory::rows(64));
    w.room(8, 4)[3].store(4, Relaxed);
    w.set(9, 7);
    assert_eq!((w.part(8, 4).collect(), w.get(12), w.behind(9).get(0)), (vec![0, 7, 0, 4], 0, 7));
    assert!(Words::default().is_empty() && !w.is_empty() && w.len() == 64);
}
