//! The global allocator: for the short lists that are not in reserved memory (see `util`). Blocks have sizes of powers
//! of two; each thread cuts them from pages of its own and keeps those that are freed for itself, so no thread ever
//! waits for another. macOS' `malloc` needs a millisecond with eight new threads until it no longer does.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Larger blocks are left to the system, and so are the few that must be aligned to more than 16 bytes: a freed block
/// can become any other of its size, so all have the same alignment.
const MAX: usize = 1 << LOG;
const LOG: usize = 16;
/// No list of ours is this large. An endless loop that fills one ends here ("memory allocation failed") instead of
/// taking down the machine.
const TOO_MUCH: usize = 2 << 30;
const CHUNK: usize = 1 << 20;
struct Heap {
    at: Cell<usize>,
    end: Cell<usize>,
    free: [Cell<*mut u8>; LOG + 1],
    /// How many are in each of these lists, while threads exchange them.
    count: [Cell<u32>; LOG + 1],
}
/// Do threads give each other what they have too much of? In a process that stays for many builds: where one thread
/// always makes what another one drops, the first would ask for more for ever.
static SHARED: AtomicBool = AtomicBool::new(false);
pub fn share() {
    SHARED.store(true, Relaxed);
}
/// By size: bundles of free blocks. The second word of the first block has the address of the next bundle.
static BUNDLES: [crate::util::Spin<usize>; LOG + 1] = [const { crate::util::Spin::of(0) }; LOG + 1];
/// So many blocks of `n` bytes are a bundle.
fn bundle(n: usize) -> u32 {
    ((128 << 10) / n).clamp(2, 256) as u32
}
thread_local! {
    static HEAP: Heap = const {
        Heap {
            at: Cell::new(0),
            end: Cell::new(0),
            free: [const { Cell::new(null_mut()) }; LOG + 1],
            count: [const { Cell::new(0) }; LOG + 1],
        }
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
    /// A block of `n` bytes, a power of two, and whether it is known to be zero.
    #[inline]
    fn get(&self, n: usize) -> (*mut u8, bool) {
        let f = &self.free[n.trailing_zeros() as usize];
        let p = f.get();
        // A free block starts with the address of the next.
        if !p.is_null() {
            f.set(unsafe { *(p as *mut *mut u8) });
            if SHARED.load(Relaxed) {
                let count = &self.count[n.trailing_zeros() as usize];
                count.set(count.get().saturating_sub(1));
            }
            return (p, false);
        }
        if SHARED.load(Relaxed) {
            if let Some(p) = self.from_others(n) {
                return (p, false);
            }
        }
        let mut p = self.at.get();
        if p + n > self.end.get() {
            p = crate::util::reserve_kept(CHUNK) as usize;
            self.end.set(p + CHUNK);
        }
        self.at.set(p + n);
        (p as *mut u8, true)
    }
    #[cold]
    fn from_others(&self, n: usize) -> Option<*mut u8> {
        let k = n.trailing_zeros() as usize;
        let p = {
            let mut l = BUNDLES[k].lock();
            let p = *l as *mut usize;
            if p.is_null() {
                return None;
            }
            *l = unsafe { *p.add(1) };
            p
        };
        self.free[k].set(unsafe { *p } as *mut u8);
        self.count[k].set(bundle(n) - 1);
        Some(p as *mut u8)
    }
    /// This thread has two bundles of blocks of `n` bytes: others may need one.
    #[cold]
    fn to_others(&self, n: usize) {
        let k = n.trailing_zeros() as usize;
        let first = self.free[k].get() as *mut usize;
        let mut last = first;
        unsafe {
            for _ in 1..bundle(n) {
                last = *last as *mut usize;
            }
            self.free[k].set(*last as *mut u8);
            *last = 0;
            self.count[k].set(self.count[k].get() - bundle(n));
            let mut l = BUNDLES[k].lock();
            *first.add(1) = *l;
            *l = first as usize;
        }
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
        if n > MAX {
            return System.dealloc(p, l);
        }
        HEAP.with(|h| {
            let f = &h.free[n.trailing_zeros() as usize];
            *(p as *mut *mut u8) = f.get();
            f.set(p);
            if SHARED.load(Relaxed) {
                let count = &h.count[n.trailing_zeros() as usize];
                count.set(count.get() + 1);
                if count.get() >= 2 * bundle(n) {
                    h.to_others(n);
                }
            }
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
