//! The global allocator: for the short lists that are not in reserved memory (see `util`). Blocks have sizes of powers
//! of two; each thread cuts them from pages of its own and keeps those that are freed for itself, so no thread ever
//! waits for another. macOS' `malloc` needs a millisecond with eight new threads until it no longer does.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::null_mut;

/// Larger blocks are left to the system, and so are the few that must be aligned to more than 16 bytes: a freed block
/// can become any other of its size, so all have the same alignment.
const MAX: usize = 1 << LOG;
const LOG: usize = 16;
/// No list of ours is this large. An endless loop that fills one ends here ("memory allocation failed") instead of
/// taking down the machine.
const TOO_MUCH: usize = 2 << 30;
const CHUNK: usize = 1 << 20;
/// The least that is asked for at once.
const PAGES: usize = 1 << 16;
struct Heap {
    at: Cell<usize>,
    end: Cell<usize>,
    /// Up to here the system has been asked for the pages.
    ready: Cell<usize>,
    /// How much has been taken in all.
    taken: Cell<usize>,
    free: [Cell<*mut u8>; LOG + 1],
}
thread_local! {
    static HEAP: Heap = const {
        Heap { at: Cell::new(0), end: Cell::new(0), ready: Cell::new(0), taken: Cell::new(0), free: [const { Cell::new(null_mut()) }; LOG + 1] }
    };
}
pub struct Global;

#[inline]
fn size(l: Layout) -> usize {
    if l.align() > 16 {
        return usize::MAX;
    }
    l.size().max(16).next_power_of_two()
}
impl Heap {
    /// Asks the system for pages up to `least` and some behind it, which takes one call where each page would be a fault:
    /// half as many as there are already, so a thread that needs little gets little.
    #[cold]
    fn get_pages(&self, least: usize) {
        let from = self.ready.get();
        let more = (self.taken.get() / 2).max(PAGES);
        let to = (least.max(from + more)).next_multiple_of(crate::memory::PAGE).min(self.end.get());
        crate::memory::soon_written_at(from, to - from);
        self.taken.set(self.taken.get() + (to - from));
        self.ready.set(to);
    }
    /// A block of `n` bytes, a power of two, and whether it is known to be zero.
    #[inline]
    fn get(&self, n: usize) -> (*mut u8, bool) {
        let f = &self.free[n.trailing_zeros() as usize];
        let p = f.get();
        // A free block starts with the address of the next.
        if !p.is_null() {
            f.set(unsafe { *(p as *mut *mut u8) });
            return (p, false);
        }
        let mut p = self.at.get();
        if p + n > self.end.get() {
            p = crate::memory::reserve_kept(CHUNK).start() as usize;
            self.end.set(p + CHUNK);
            self.ready.set(p);
        }
        self.at.set(p + n);
        if p + n > self.ready.get() {
            self.get_pages(p + n);
        }
        (p as *mut u8, true)
    }
}
unsafe impl GlobalAlloc for Global {
    #[inline]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let n = size(l);
        if n > MAX {
            return if l.size() > TOO_MUCH {
                null_mut()
            } else {
                System.alloc(l)
            };
        }
        HEAP.with(|h| h.get(n).0)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let n = size(l);
        if n > MAX {
            return if l.size() > TOO_MUCH {
                null_mut()
            } else {
                System.alloc_zeroed(l)
            };
        }
        let (p, zero) = HEAP.with(|h| h.get(n));
        if !zero {
            p.write_bytes(0, l.size());
        }
        p
    }
    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let n = size(l);
        if cfg!(debug_assertions) {
            // Who still reads it is not to find what was there.
            p.write_bytes(0xde, l.size());
        }
        if n > MAX {
            return System.dealloc(p, l);
        }
        HEAP.with(|h| {
            let f = &h.free[n.trailing_zeros() as usize];
            *(p as *mut *mut u8) = f.get();
            f.set(p);
        });
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let to = Layout::from_size_align_unchecked(new, l.align());
        let (a, b) = (size(l), size(to));
        if a == b && a <= MAX {
            return p;
        }
        if a > MAX && b > MAX {
            return if new > TOO_MUCH {
                null_mut()
            } else {
                System.realloc(p, l, new)
            };
        }
        let q = self.alloc(to);
        if !q.is_null() {
            std::ptr::copy_nonoverlapping(p, q, l.size().min(new));
            self.dealloc(p, l);
        }
        q
    }
}
