//! The global allocator: for the short lists that are not in reserved memory (see `util`). Blocks have sizes of powers
//! of two. Each thread cuts them from pages of its own and keeps some of those that are freed, so it hardly ever has to
//! do with another. macOS' `malloc` needs a millisecond with eight new threads until it no longer does.
//!  What a thread has too much of, and all it has when it ends, goes to the others, a batch at a time: in a process
//! that stays, some threads make what others free, and rounds of work begin and end threads. Else each of them would
//! take new memory for ever, though no more is in use.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::*};

/// Larger blocks are left to the system, and so are the few that must be aligned to more than 16 bytes: a freed block
/// can become any other of its size, so all have the same alignment.
const MAX: usize = 1 << LOG;
const LOG: usize = 16;
/// The smallest block, which has room for two addresses.
const MIN: usize = 16;
/// No list of ours is this large. An endless loop that fills one ends here ("memory allocation failed") instead of
/// taking down the machine.
const TOO_MUCH: usize = 2 << 30;
const CHUNK: usize = 1 << 20;

/// A free block starts with the address of the next one in its list.
/// SAFETY: `p` is a block of ours, so it has room for two addresses and is aligned for them. Who reads or writes there
/// has it alone: nobody uses it any more, and it is in no list of another thread.
unsafe fn next(p: *mut u8) -> *mut *mut u8 {
    p as *mut *mut u8
}
/// The first block of a list that lies with the others has behind it the address of the next such list.
/// SAFETY: as for `next`. Once the list lies with the others, only who has their lock may read or write there.
unsafe fn next_list(p: *mut u8) -> *mut *mut u8 {
    (p as *mut *mut u8).add(1)
}

/// Lists that belong to no thread. Whoever has the lock only takes or puts one, so nobody waits for long. No `Mutex`:
/// on some systems that one allocates.
struct Shared {
    is_locked: AtomicBool,
    /// Changed only by who has the lock.
    first: AtomicPtr<u8>,
}
impl Shared {
    const fn new() -> Self {
        Shared { is_locked: AtomicBool::new(false), first: AtomicPtr::new(null_mut()) }
    }
    fn locked<R>(&self, f: impl FnOnce(&AtomicPtr<u8>) -> R) -> R {
        while self.is_locked.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
            std::thread::yield_now();
        }
        let r = f(&self.first);
        self.is_locked.store(false, Release);
        r
    }
    /// SAFETY: the list is the caller's, who forgets it.
    unsafe fn put(&self, list: *mut u8) {
        self.locked(|first| {
            *next_list(list) = first.load(Relaxed);
            first.store(list, Relaxed);
        });
    }
    fn take(&self) -> *mut u8 {
        // Mostly there is none, and nobody needs the lock to see that.
        if self.first.load(Relaxed).is_null() {
            return null_mut();
        }
        self.locked(|first| {
            let list = first.load(Relaxed);
            if !list.is_null() {
                // SAFETY: `put` has written it, and the list is nobody else's.
                first.store(unsafe { *next_list(list) }, Relaxed);
            }
            list
        })
    }
}
/// By the size of their blocks. Each list has one block more than `batch` says.
static LISTS: [Shared; LOG + 1] = [const { Shared::new() }; LOG + 1];
/// Shorter ones, of threads that have ended.
static PARTS: [Shared; LOG + 1] = [const { Shared::new() }; LOG + 1];
/// Rests of chunks whose threads have ended. Each starts with where it ends.
static RESTS: Shared = Shared::new();

/// The free blocks of one size that a thread has.
struct Free {
    first: Cell<*mut u8>,
    /// Another list, as long as those in `LISTS`. So a thread that frees and takes in turn at the edge of a
    /// batch does not ask the others each time.
    full: Cell<*mut u8>,
    /// So many more may come into `first`: with those that are in it, always `batch`. If it were only about right,
    /// lists would get longer from thread to thread. None at the beginning and when the thread is over, so that
    /// `look_after` sees each that comes.
    room: Cell<u32>,
}
impl Free {
    const fn new() -> Self {
        Free { first: Cell::new(null_mut()), full: Cell::new(null_mut()), room: Cell::new(0) }
    }
}
struct Heap {
    at: Cell<usize>,
    end: Cell<usize>,
    free: [Free; LOG + 1],
    /// Whether `End` is there.
    has_end: Cell<bool>,
    /// The thread is over, and only the last of what it had is dropped now: nothing stays here any more.
    is_over: Cell<bool>,
}
/// Gives away all that the thread has when it ends.
struct End;
impl Drop for End {
    fn drop(&mut self) {
        HEAP.with(|h| {
            h.is_over.set(true);
            h.give_all();
        });
    }
}
thread_local! {
    static HEAP: Heap = const {
        Heap {
            at: Cell::new(0),
            end: Cell::new(0),
            free: [const { Free::new() }; LOG + 1],
            has_end: Cell::new(false),
            is_over: Cell::new(false),
        }
    };
    static END: End = const { End };
}
pub struct Global;

#[inline]
fn size(l: Layout) -> usize {
    if l.align() > 16 {
        return usize::MAX;
    }
    l.size().max(MIN).next_power_of_two()
}
/// How many blocks of this size go to the others together.
#[inline]
fn batch(n: usize) -> u32 {
    (MAX / n).clamp(4, 1024) as u32
}
/// How many blocks a list has.
fn length(list: *mut u8) -> u32 {
    // SAFETY: only for lists that are the caller's.
    let following = |p: &*mut u8| Some(unsafe { *next(*p) }).filter(|p| !p.is_null());
    std::iter::successors(Some(list).filter(|p| !p.is_null()), following).count() as u32
}
impl Heap {
    /// A block of `n` bytes, a power of two, and whether it is known to be zero.
    #[inline]
    fn get(&self, n: usize) -> (*mut u8, bool) {
        let f = &self.free[n.trailing_zeros() as usize];
        let p = f.first.get();
        if !p.is_null() {
            // SAFETY: a free block, which is this thread's.
            f.first.set(unsafe { *next(p) });
            f.room.set(f.room.get().wrapping_add(1));
            return (p, false);
        }
        self.get_more(n)
    }
    #[inline(never)]
    fn get_more(&self, n: usize) -> (*mut u8, bool) {
        self.notice_end();
        let class = n.trailing_zeros() as usize;
        let f = &self.free[class];
        let mut list = f.full.replace(null_mut());
        if list.is_null() {
            list = LISTS[class].take();
        }
        let mut room = 0;
        if list.is_null() {
            list = PARTS[class].take();
            room = batch(n) + 1 - length(list);
        }
        let got = if list.is_null() {
            (self.cut(n), true)
        } else {
            // SAFETY: a list of free blocks, which is this thread's now.
            f.first.set(unsafe { *next(list) });
            f.room.set(room);
            (list, false)
        };
        if self.is_over.get() {
            self.give_all();
        }
        got
    }
    /// The next `n` bytes of the chunk. All of it is new, but for the first 16 bytes of a rest, which are cleared.
    fn cut(&self, n: usize) -> *mut u8 {
        while self.at.get() + n > self.end.get() {
            self.cut_up_rest();
            let rest = RESTS.take();
            if rest.is_null() {
                let p = crate::memory::reserve_kept(CHUNK).start() as usize;
                self.at.set(p);
                self.end.set(p + CHUNK);
            } else {
                // SAFETY: `give_all` has written where it ends, and `put` the address behind it.
                unsafe {
                    self.end.set(*next(rest) as usize);
                    rest.write_bytes(0, MIN);
                }
                self.at.set(rest as usize);
            }
        }
        let p = self.at.get();
        self.at.set(p + n);
        p as *mut u8
    }
    /// What is left of the chunk is too short for what is wanted: it becomes smaller blocks.
    fn cut_up_rest(&self) {
        while self.end.get() - self.at.get() >= MIN {
            let class = (self.end.get() - self.at.get()).ilog2() as usize;
            let p = self.at.get() as *mut u8;
            self.at.set(self.at.get() + (1 << class));
            // SAFETY: nobody has had it yet, and it is as long as blocks of this class are.
            unsafe { self.put(p, 1 << class) };
        }
    }
    /// SAFETY: a block of `n` bytes that nobody uses any more.
    #[inline]
    unsafe fn put(&self, p: *mut u8, n: usize) {
        let f = &self.free[n.trailing_zeros() as usize];
        *next(p) = f.first.get();
        f.first.set(p);
        match f.room.get() {
            0 => self.look_after(n),
            room => f.room.set(room - 1),
        }
    }
    /// A list is as long as it may be, or the first block came, or one came when all is over.
    #[cold]
    fn look_after(&self, n: usize) {
        let is_first = self.notice_end();
        if self.is_over.get() {
            return self.give_all();
        }
        let class = n.trailing_zeros() as usize;
        let f = &self.free[class];
        if is_first {
            return f.room.set(batch(n) - 1);
        }
        let full = f.full.replace(f.first.replace(null_mut()));
        f.room.set(batch(n));
        if !full.is_null() {
            // SAFETY: it is this thread's, and is nowhere here any more.
            unsafe { LISTS[class].put(full) };
        }
    }
    /// From now on the end of the thread is noticed, and its lists have room. Was this the first time?
    fn notice_end(&self) -> bool {
        if self.has_end.replace(true) {
            return false;
        }
        // It is too late when the thread ends just now.
        if END.try_with(|_| ()).is_err() {
            self.is_over.set(true);
        } else {
            let sizes = (0..=LOG).map(|class| batch(1 << class));
            self.free.iter().zip(sizes).for_each(|(f, room)| f.room.set(room));
        }
        true
    }
    fn give_all(&self) {
        for (class, f) in self.free.iter().enumerate() {
            f.room.set(0);
            for (lists, list) in [(&PARTS, &f.first), (&LISTS, &f.full)] {
                let list = list.replace(null_mut());
                if !list.is_null() {
                    // SAFETY: it is this thread's, and is nowhere here any more.
                    unsafe { lists[class].put(list) };
                }
            }
        }
        let (at, end) = (self.at.replace(0), self.end.replace(0));
        if end - at >= MIN {
            let rest = at as *mut u8;
            // SAFETY: nobody has had it yet, and there is room for two addresses.
            unsafe {
                *next(rest) = end as *mut u8;
                RESTS.put(rest);
            }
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
        if cfg!(debug_assertions) {
            // Who still reads it is not to find what was there.
            p.write_bytes(0xde, l.size());
        }
        if n > MAX {
            return System.dealloc(p, l);
        }
        HEAP.with(|h| h.put(p, n));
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

#[cfg(test)]
mod tests {
    use crate::memory::maps;

    /// Threads begin, make what the first one frees, and end. The same memory serves all rounds.
    #[test]
    fn threads_that_come_and_go() {
        let round = |round: usize| {
            let made: Vec<Vec<Box<[usize]>>> = std::thread::scope(|scope| {
                let make = |thread: usize| {
                    move || {
                        (0..400)
                            .map(|i| vec![thread * i + round; i % 90 + 1].into_boxed_slice())
                            .collect()
                    }
                };
                let threads: Vec<_> = (0..4).map(|thread| scope.spawn(make(thread))).collect();
                threads.into_iter().map(|thread| thread.join().unwrap()).collect()
            });
            for (thread, made) in made.iter().enumerate() {
                for (i, x) in made.iter().enumerate() {
                    assert!(x.len() == i % 90 + 1 && x.iter().all(|&x| x == thread * i + round));
                }
            }
        };
        (0..100).for_each(round);
        let before = maps();
        (100..3000).for_each(round);
        // Other tests run beside it. If each thread took its own, it would be over 11,000.
        let more = maps() - before;
        assert!(more < 1000, "{more} new pieces of memory");
    }
}
