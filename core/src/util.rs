//! Tables of the compiler (`VArr`), which never move and pay only for the pages that they touch, and small helpers.
use crate::{
    keys::Key,
    memory::{reserve, reserve_sure, Lent, Stretch},
    zeroed::Zeroed,
};
use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::ops::{Deref, Index};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::Arc;

/// Append-only array with a stable address. `push` needs external synchronisation; reads of published elements are
/// free. The length sits in front of the elements: it changes while other threads read the pointers here, which must
/// not share its cache line.
pub struct VArr<T, K = usize> {
    ptr: *mut T,
    cap: usize,
    /// How many there are: before the first one, or where the crate that has this part counts, see shared.rs.
    n: &'static AtomicUsize,
    /// Where it lies, with what is before the first row.
    all: Stretch,
    /// See `shared::TABLES`.
    pub table: u8,
    /// Its memory, if that goes back one day: with the last of all that see these rows.
    room: Option<Arc<Lent<u8>>>,
    key: PhantomData<fn(K)>,
}
/// Keeps a value that several threads write away from its neighbours.
#[repr(align(128))]
#[derive(Default)]
pub struct Alone<T>(pub T);
pub const FRONT: usize = 128;
const FULL: &str = "the program is too big: a table of the compiler is full";
/// A lock for sections of a few dozen instructions: waiting for one must not put the thread to sleep. What it is for
/// are atomics beside it.
#[derive(Default)]
pub struct Spin(AtomicBool);
pub struct Held<'a>(&'a Spin);
impl Spin {
    pub const fn new() -> Self {
        Spin(AtomicBool::new(false))
    }
    #[inline]
    pub fn lock(&self) -> Held<'_> {
        let mut n = 0u32;
        while self.0.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
            while self.0.load(Relaxed) {
                n += 1;
                if n % 256 == 0 {
                    std::thread::yield_now();
                } else {
                    std::hint::spin_loop();
                }
            }
        }
        Held(self)
    }
}
impl Drop for Held<'_> {
    #[inline]
    fn drop(&mut self) {
        self.0 .0.store(false, Release);
    }
}
// SAFETY: rows that threads may share and send. Only `at` gives a row to be changed, and only between the phases.
unsafe impl<T: Send + Sync, K> Sync for VArr<T, K> {}
unsafe impl<T: Send + Sync, K> Send for VArr<T, K> {}
#[cold]
#[inline(never)]
#[track_caller]
fn behind(i: usize, cap: usize) -> ! {
    panic!("row {i} is behind a table with room for {cap}")
}
impl<T: Zeroed, K> VArr<T, K> {
    fn at_front(all: Stretch, cap: usize) -> Self {
        const { assert!(!std::mem::needs_drop::<T>(), "nobody drops the rows of a table") };
        const { assert!(std::mem::align_of::<T>() <= FRONT) };
        VArr {
            ptr: all.start().wrapping_add(FRONT) as *mut T,
            cap,
            n: &crate::memory::all(all.cut(0, std::mem::size_of::<usize>()))[0],
            all,
            table: 0,
            room: None,
            key: PhantomData,
        }
    }
    /// For arrays that are filled front to back and may get large.
    pub fn large(cap: usize) -> Self {
        Self::at_front(reserve_sure(cap * std::mem::size_of::<T>() + FRONT, 0), cap)
    }
    pub fn new(cap: usize) -> Self {
        Self::at_front(reserve(cap * std::mem::size_of::<T>() + FRONT), cap)
    }
    /// The same for a table that goes with the crate that has it: its memory is that of others then.
    pub fn lent(cap: usize) -> Self {
        let room = Lent::new(cap * std::mem::size_of::<T>() + FRONT);
        let table = Self::at_front(room.stretch(), cap);
        VArr { room: Some(Arc::new(room)), ..table }
    }
}
impl<T: Zeroed, K: Key> VArr<T, K> {
    /// Row `i`, whether it is written yet or not, for a table of which another one says how long it is.
    #[inline]
    #[track_caller]
    pub fn row(&self, i: K) -> &T {
        let i = i.row();
        if i >= self.cap {
            behind(i, self.cap);
        }
        // SAFETY: there is room for it, and what is not written is all 0, a value of `T`.
        unsafe { &*self.ptr.add(i) }
    }
}
impl<T: Zeroed> VArr<T, usize> {
    /// The first `n` rows, written or not.
    pub fn first(&self, n: usize) -> &[T] {
        assert!(n <= self.cap);
        // SAFETY: as in `row`.
        unsafe { std::slice::from_raw_parts(self.ptr, n) }
    }
}
impl<T, K: Key> VArr<T, K> {
    /// Macros can make any amount of code of a few lines. Whoever asks how long the table is does not hear of rows that
    /// nobody got. If it is the window of a crate, that crate gets a larger one: `Stop::Room`.
    #[cold]
    #[inline(never)]
    fn full(&self) -> ! {
        self.count().store(self.cap, Release);
        if self.table != 0 {
            crate::glob::fail(0, FULL)
        }
        crate::limits::is_full(FULL)
    }
    /// For who holds a lock when it adds a few rows, before it takes that: the lock would break for all others if it
    /// found the table full. `AT_ONCE` rows are left for all threads together that have asked at the same time.
    #[inline]
    pub fn has_room(&self) {
        const AT_ONCE: usize = 1 << 10;
        if self.len() + AT_ONCE > self.cap {
            crate::limits::is_full(FULL);
        }
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.count().load(Acquire)
    }
    #[inline]
    pub fn push(&self, v: T) -> K::New {
        let n = self.count().load(Relaxed);
        if n >= self.cap {
            self.full();
        }
        // SAFETY: there is room, and nobody looks at the row before the number below says that it is there.
        unsafe { self.ptr.add(n).write(v) };
        assert_eq!(self.count().swap(n + 1, AcqRel), n, "two threads push to one table");
        K::new(n)
    }
    /// Appends a row. Several threads may do so, or `extend`, as long as nobody uses `push`.
    #[inline]
    pub fn add(&self, v: T) -> K::New {
        let n = self.count().fetch_add(1, AcqRel);
        if n >= self.cap {
            self.full();
        }
        // SAFETY: there is room, and no other thread has this number.
        unsafe { self.ptr.add(n).write(v) };
        K::new(n)
    }
    /// Appends a run of elements. Safe to call from several threads as long as nobody uses `push`.
    pub fn extend(&self, v: &[T]) -> K::New
    where
        T: Clone,
    {
        let n = self.count().fetch_add(v.len(), AcqRel);
        if v.len() > self.cap.saturating_sub(n) {
            self.full();
        }
        for (i, x) in v.iter().enumerate() {
            // SAFETY: there is room, and no other thread has these numbers.
            unsafe { self.ptr.add(n + i).write(x.clone()) };
        }
        K::new(n)
    }
    /// Claims `n` consecutive rows, which are all 0, to be filled by the caller. Thread-safe like `extend`.
    pub fn claim(&self, n: usize) -> K::New {
        let i = self.count().fetch_add(n, AcqRel);
        if i + n > self.cap {
            self.full();
        }
        K::new(i)
    }
    /// The same for a thread that has them alone.
    #[allow(clippy::mut_from_ref)]
    pub fn room(&self, n: usize) -> &'static mut [T]
    where
        T: Zeroed,
    {
        let i = self.count().fetch_add(n, AcqRel);
        if i + n > self.cap {
            self.full();
        }
        // SAFETY: there is room, all 0, a value of `T`; nobody else has these numbers, and a table stays.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.add(i), n) }
    }
    /// The memory of the first `n` rows, with what is before them.
    pub fn memory(&self, n: usize) -> Stretch {
        self.all.cut(0, FRONT + n * std::mem::size_of::<T>())
    }
    #[inline]
    pub fn set(&self, i: K, v: T) {
        let i = i.row();
        if i >= self.cap {
            behind(i, self.cap);
        }
        // SAFETY: there is room for it.
        unsafe { self.ptr.add(i).write(v) }
    }
    /// A row to be changed: only between the phases, where this thread is the only one. What is written while others
    /// may look is a `Told` in the row.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    #[track_caller]
    pub fn at(&self, i: K) -> &mut T {
        assert!(!crate::par::is_among(), "a row of a table is changed while others may read it");
        let i = i.row();
        self.has(i);
        // SAFETY: the row is there, and no other thread is at work. That this one has no other reference to it is up to
        // the caller: a phase takes one row, changes it and lets it go.
        unsafe { &mut *self.ptr.add(i) }
    }
    #[inline]
    #[track_caller]
    pub fn slice(&self, s: K, n: usize) -> &[T] {
        let s = s.row();
        debug_assert!(s + n <= self.len());
        if s > self.cap || n > self.cap - s {
            behind(s.saturating_add(n), self.cap);
        }
        // SAFETY: there is room for so many, and what is not written is all 0, a value of `T`.
        unsafe { std::slice::from_raw_parts(self.ptr.add(s), n) }
    }
    /// All rows that are there.
    #[inline]
    pub fn all(&self) -> &[T] {
        self.slice(K::of_row(0), self.len())
    }
    pub fn set_len(&self, n: usize) {
        self.count().store(n, Release);
        if n > self.cap {
            self.full();
        }
    }
    /// `set` for a table that is filled in any order, a row for each of another one. It is as long as its last row.
    #[inline]
    pub fn put(&self, i: K, v: T) {
        self.set(i, v);
        self.count().fetch_max(i.row() + 1, AcqRel);
    }
}
impl<T, K> VArr<T, K> {
    pub fn cap(&self) -> usize {
        self.cap
    }
    /// The same rows for somebody else, who counts with `n` and may go up to `cap`.
    /// # Safety
    /// No two may write the same rows.
    pub unsafe fn part(&self, n: &'static AtomicUsize, cap: usize, table: u8) -> Self {
        VArr {
            ptr: self.ptr,
            all: self.all,
            cap,
            n,
            table,
            room: self.room.clone(),
            key: PhantomData,
        }
    }
    /// The same table, which ends at row `end` if that is before its end.
    pub fn up_to(self, end: usize) -> Self {
        VArr { cap: self.cap.min(end), ..self }
    }
    /// The same table, with all that is and will be in it.
    pub fn shared(&self) -> Self {
        VArr { room: self.room.clone(), ..*self }
    }
    /// Stops the compiler if there is no room for a row `i`: a number of something else, or with a flag still in it,
    /// must not give what lies behind the table. It is the room and not the length that counts, as that lies beside the
    /// pointer, where the length would be one more line of the cache: docs/research/table-checks.md has what each
    /// costs. A row between the two is all 0, which is a value of `T`, as it is `Zeroed`. With debug assertions the
    /// length counts.
    #[inline(always)]
    #[track_caller]
    fn has(&self, i: usize) {
        debug_assert!(i < self.count().load(Relaxed));
        if i >= self.cap {
            behind(i, self.cap);
        }
    }
    #[inline]
    fn count(&self) -> &AtomicUsize {
        self.n
    }
}
impl<T, K: Key> Index<K> for VArr<T, K> {
    type Output = T;
    #[inline]
    #[track_caller]
    fn index(&self, i: K) -> &T {
        let i = i.row();
        self.has(i);
        // SAFETY: there is room for it, see `has`.
        unsafe { &*self.ptr.add(i) }
    }
}
/// Finds entries of a list by a key, the last one first, where the list grows and shrinks only at its end: each entry
/// knows the one before it in the same bucket. The list itself is the caller's.
#[derive(Default)]
pub struct Buckets {
    /// Of each bucket the last entry + 1.
    last: Vec<u32>,
    /// Of each entry its key, mixed, and the entry + 1 before it in its bucket.
    before: Vec<(u32, u32)>,
}
impl Buckets {
    #[inline]
    fn mixed(key: (u32, u32)) -> u32 {
        key.0.wrapping_mul(0x9e37_79b1) ^ key.1.wrapping_mul(0x85eb_ca6b)
    }
    /// The number of buckets is a power of two, at least 256.
    #[inline]
    fn bucket(&self, mixed: u32) -> usize {
        (mixed >> (32 - self.last.len().trailing_zeros())) as usize
    }
    /// The next entry of the list has this key.
    pub fn push(&mut self, key: (u32, u32)) {
        if self.before.len() >= 4 * self.last.len() {
            self.grow();
        }
        let mixed = Self::mixed(key);
        let of = self.bucket(mixed);
        self.before.push((mixed, self.last[of]));
        self.last[of] = self.before.len() as u32;
    }
    #[cold]
    fn grow(&mut self) {
        let n = (8 * self.last.len()).max(256);
        self.last.clear();
        self.last.resize(n, 0);
        for i in 0..self.before.len() {
            let of = self.bucket(self.before[i].0);
            self.before[i].1 = std::mem::replace(&mut self.last[of], i as u32 + 1);
        }
    }
    pub fn truncate(&mut self, n: usize) {
        while self.before.len() > n {
            let (mixed, before) = self.before.pop().unwrap();
            let of = self.bucket(mixed);
            self.last[of] = before;
        }
    }
    /// The last entry that may have this key and for which `is_it` holds.
    #[inline]
    pub fn find(&self, key: (u32, u32), is_it: impl Fn(usize) -> bool) -> Option<usize> {
        if self.last.is_empty() {
            return None;
        }
        let mut next = self.last[self.bucket(Self::mixed(key))];
        while next != 0 {
            let i = next as usize - 1;
            if is_it(i) {
                return Some(i);
            }
            next = self.before[i].1;
        }
        None
    }
}

/// For `N` lists of notes about instructions, from which those about instruction `n` and later are taken out time and
/// again: how much of each list need not be looked at, as it was before that only about earlier ones.
pub struct Settled<const N: usize> {
    /// The first so many notes of each list are about instructions below the first number.
    marks: Vec<(u32, [u32; N])>,
}
impl<const N: usize> Default for Settled<N> {
    fn default() -> Self {
        Settled { marks: vec![] }
    }
}
impl<const N: usize> Settled<N> {
    /// From where on to look for notes about instruction `n` and later.
    pub fn before(&mut self, n: u32) -> [u32; N] {
        while self.marks.last().is_some_and(|m| m.0 > n) {
            self.marks.pop();
        }
        self.marks.last().map_or([0; N], |m| m.1)
    }
    /// All notes in the lists, which are so long, are about instructions below `n`: the last that `before` was asked
    /// for.
    pub fn set(&mut self, n: u32, lens: [usize; N]) {
        let lens = lens.map(|x| x as u32);
        match self.marks.last_mut() {
            Some(m) if m.0 == n => m.1 = lens,
            _ => self.marks.push((n, lens)),
        }
    }
    /// List `k` has a new note at `i`, not at its end.
    pub fn inserted(&mut self, k: usize, i: usize) {
        for m in &mut self.marks {
            m.1[k] = m.1[k].min(i as u32);
        }
    }
    pub fn clear(&mut self) {
        self.marks.clear();
    }
}
/// Keeps of the entries from number `from` on those that `keep` holds for.
pub fn retain_from<T: Copy>(l: &mut Vec<T>, from: u32, mut keep: impl FnMut(&T) -> bool) {
    let mut to = from as usize;
    // Only so often, or it would be as slow as looking at all of them.
    debug_assert!(l.len() > 1000 || l[..to].iter().all(&mut keep));
    for i in to..l.len() {
        if keep(&l[i]) {
            l[to] = l[i];
            to += 1;
        }
    }
    l.truncate(to);
}

/// Something that is told once, by whoever finds it out. Until then it is what it was made with.
#[derive(Default)]
pub struct SetOnce<T> {
    before: T,
    told: std::sync::OnceLock<T>,
}
impl<T> SetOnce<T> {
    pub const fn new(before: T) -> Self {
        SetOnce { before, told: std::sync::OnceLock::new() }
    }
    /// Stops the compiler if it was told already: somebody may have used the first.
    #[track_caller]
    pub fn tell(&self, x: T) {
        assert!(self.told.set(x).is_ok(), "something is told a second time");
    }
    pub fn is_told(&self) -> bool {
        self.told.get().is_some()
    }
}
impl<T> Deref for SetOnce<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        self.told.get().unwrap_or(&self.before)
    }
}
impl<T> From<T> for SetOnce<T> {
    fn from(before: T) -> Self {
        SetOnce::new(before)
    }
}
/// Something that is written only in serial phases, when no other thread looks at it. Whoever asks to write it within
/// `par`, `map` or `crowd` stops the compiler, however many threads there are.
#[derive(Default)]
pub struct Phase<T>(UnsafeCell<T>);
// SAFETY: `get_mut` is refused where other threads may be reading.
unsafe impl<T: Send + Sync> Sync for Phase<T> {}
impl<T> Phase<T> {
    pub const fn new(v: T) -> Self {
        Phase(UnsafeCell::new(v))
    }
    #[allow(clippy::mut_from_ref)]
    #[track_caller]
    pub fn get_mut(&self) -> &mut T {
        assert!(!crate::par::is_among(), "something for serial phases is written while others may read it");
        // SAFETY: no other thread is at work, as the line above makes sure. That this thread has no other reference to
        // it is up to the caller.
        unsafe { &mut *self.0.get() }
    }
}
impl<T> Deref for Phase<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        // SAFETY: `get_mut` gives the only other reference, and not while several threads are at work.
        unsafe { &*self.0.get() }
    }
}

/// Equality of short lists, without a call of `memcmp`.
#[inline]
pub fn same<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}
/// A list, mostly of types, that is rarely long: up to 8 without an allocation.
pub struct Few<T: Default>(tinyvec::TinyVec<[T; 8]>);
impl<T: Copy + Default> Few<T> {
    /// An empty list, to be filled where it is.
    #[inline(always)]
    pub fn new() -> Self {
        Few(tinyvec::TinyVec::Inline(tinyvec::ArrayVec::from_array_empty([T::default(); 8])))
    }
    /// Adds all of these.
    #[inline]
    pub fn fill(&mut self, l: impl Iterator<Item = T>) -> &[T] {
        for x in l {
            self.push(x);
        }
        self
    }
    #[inline]
    pub fn push(&mut self, x: T) {
        self.0.push(x);
    }
}
impl<T: Default> Deref for Few<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        &self.0
    }
}

#[inline]
pub fn mix(a: u64, b: u64) -> u64 {
    let r = (a as u128) * (b as u128);
    (r as u64) ^ ((r >> 64) as u64)
}

/// A value for each number, of which few are asked about: numbers of items and types have wide gaps, and a list as long
/// as the largest would have to be cleared for each reader of bodies. What was never set is the default.
#[derive(Default)]
pub struct Pages<T> {
    /// Which of `pages` has the numbers that begin with this.
    at: HashMap<u32, u32, crate::ids::Bh>,
    pages: Vec<[T; PAGE_OF]>,
    /// The last one that was asked for.
    last: std::cell::Cell<(u32, u32)>,
}
const PAGE_OF: usize = 128;
impl<T: Copy + Default> Pages<T> {
    #[inline]
    fn page(&self, k: u32) -> Option<u32> {
        let l = self.last.get();
        if l.0 == k + 1 {
            return Some(l.1);
        }
        let p = *self.at.get(&k)?;
        self.last.set((k + 1, p));
        Some(p)
    }
    #[inline]
    pub fn get(&self, i: usize) -> T {
        match self.page((i / PAGE_OF) as u32) {
            Some(p) => self.pages[p as usize][i % PAGE_OF],
            None => T::default(),
        }
    }
    #[inline]
    pub fn at(&mut self, i: usize) -> &mut T {
        let k = (i / PAGE_OF) as u32;
        let p = self.page(k).unwrap_or_else(|| {
            let p = self.pages.len() as u32;
            self.pages.push([T::default(); PAGE_OF]);
            self.at.insert(k, p);
            p
        });
        &mut self.pages[p as usize][i % PAGE_OF]
    }
}

/// Starts `c`, a program that this process may just have written. Another thread that starts one at the same moment has
/// a copy of the file still open for writing in the new process, until that becomes its program: then the system says
/// that the file is busy. On a machine with much to do that can take long, but not for ever.
pub fn start(c: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    const BUSY: i32 = 26;
    let mut n = 0;
    loop {
        match c.spawn() {
            Err(e) if e.raw_os_error() == Some(BUSY) && n < 10_000 => {
                n += 1;
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
            r => return r,
        }
    }
}
