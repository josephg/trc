//! What the crates of a project share, and how their numbers are kept apart: docs/design/engine.md.
//!
//! All crates of a build lie in one set of tables. Each has a *window* of numbers there, the same in all tables of
//! items, given out in an order in which a crate comes behind all that it needs. So for each crate what is below its
//! own is that of others or of the library, as when crates are compiled one after the other, while several of them fill
//! their windows at the same time. Between windows are holes, which cost addresses and no memory. A crate sees the
//! windows of the crates below it and no others: `G::sees_item`.
//!
//! Types and symbols are the same for all: their numbers are given out one by one. Room for expansions of macros is
//! handed out in pieces, each of one crate.
//!
//! A compilation alone is number 0, which owns all, and pays a comparison here and there.
use crate::{glob::*, util::*};
use std::ops::Deref;
use std::sync::atomic::{AtomicPtr, AtomicU16, AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// One value for all crates of a process that need it.
pub struct One<T: 'static> {
    of: &'static T,
}
impl<T> Clone for One<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for One<T> {}
impl<T: Default> Default for One<T> {
    fn default() -> Self {
        One::new(T::default())
    }
}
impl<T> One<T> {
    pub fn new(x: T) -> Self {
        One { of: Box::leak(Box::new(x)) }
    }
}
impl<T> Deref for One<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        self.of
    }
}

/// Rows of a window are given out by this many.
const STEP: usize = 12;
/// Items have at most this many numbers: modules are told from other scopes by the bits above, see `mac::HYGIENIC`.
pub const ITEMS: usize = 1 << 25;
/// As many crates as there may be in a project.
/// Each time that a crate is read again after an edit counts.
pub const CRATES: usize = 1 << 14;
/// Tables with windows, by `VArr::table`; 0: none.
pub const TABLES: usize = 24;
/// Which crate has these rows, in units of `1 << STEP`. 0: the library, or nobody.
static ROWS: [AtomicU16; ITEMS >> STEP] = [const { AtomicU16::new(0) }; ITEMS >> STEP];
/// Room for tokens, of files and of expansions, is given out by this many, as a power of two.
pub const PIECE: usize = 12;
static PIECES: [AtomicU16; 1 << (30 - PIECE)] = [const { AtomicU16::new(0) }; 1 << (30 - PIECE)];

/// How long the part of each crate is in each table, `ends[crate * TABLES + table]`: the number of the last row + 1.
fn ends() -> &'static [AtomicUsize] {
    static ENDS: std::sync::OnceLock<&'static [AtomicUsize]> = std::sync::OnceLock::new();
    ENDS.get_or_init(|| unsafe {
        std::slice::from_raw_parts(reserve(CRATES * TABLES * 8) as *const AtomicUsize, CRATES * TABLES)
    })
}
/// The table of names of a crate that is done: slots and mask.
static NAMES: [(AtomicPtr<NameSlot>, AtomicUsize); CRATES] =
    [const { (AtomicPtr::new(std::ptr::null_mut()), AtomicUsize::new(0)) }; CRATES];

/// The part of the tables that a crate may fill. `no`: its number, 0 for a compilation alone.
#[derive(Clone, Copy, Default, Debug)]
pub struct Window {
    pub no: u16,
    pub rows: (u32, u32),
}
impl Window {
    /// The first row that is not the library's: all below were there before the project.
    pub fn first_row(&self) -> u32 {
        crate_window(1).rows.0
    }
    /// The number of the first go of this crate.
    pub fn first(&self) -> usize {
        match self.no as usize {
            0 => 0,
            n => n - (n - 1) % crate::project::GOES,
        }
    }
    /// Takes possession of the rows.
    pub fn claim(&self) {
        for i in self.rows.0 as usize >> STEP..self.rows.1 as usize >> STEP {
            ROWS[i].store(self.no, Release);
        }
        for t in 0..TABLES {
            ends()[self.no as usize * TABLES + t].store(self.rows.0 as usize, Relaxed);
        }
    }
    /// Table `v`, seen by this crate: its own rows go into its window. The names are those of `Window::of`.
    pub fn of<T>(&self, v: &VArr<T>, table: u8) -> VArr<T> {
        debug_assert!((table as usize) < TABLES && table != 0);
        if v.cap() < self.rows.1 as usize {
            fail(0, "the program is too big: a table has no room for one more crate");
        }
        unsafe { v.part(&ends()[self.no as usize * TABLES + table as usize], self.rows.1 as usize, table) }
    }
}
/// Rows for a window, rounded up.
pub fn rows(n: usize) -> usize {
    n.max(1).next_multiple_of(1 << STEP)
}
#[inline(always)]
pub fn crate_of_row(i: u32) -> u16 {
    ROWS[i as usize >> STEP].load(Relaxed)
}
#[inline(always)]
pub fn crate_of_piece(q: u32) -> u16 {
    // `NONE` is nobody's.
    PIECES.get(q as usize >> PIECE).map_or(0, |p| p.load(Relaxed))
}
/// Notes that crate `no` has the expansions from `at` on.
pub fn note_pieces(no: u16, at: usize, size: usize) {
    for i in at >> PIECE..(at + size).div_ceil(1 << PIECE) {
        PIECES[i].store(no, Relaxed);
    }
}
/// The names of crate `no` are there: from now on others may ask for them.
pub fn publish_names(no: u16, (p, slots): (*const NameSlot, usize)) {
    NAMES[no as usize].1.store(slots - 1, Relaxed);
    NAMES[no as usize].0.store(p as *mut NameSlot, Release);
}
pub fn names_of(no: u16) -> (*const NameSlot, usize) {
    (NAMES[no as usize].0.load(Acquire), NAMES[no as usize].1.load(Relaxed))
}

/// The crates whose names others may ask for.
pub fn with_names() -> impl Iterator<Item = u16> {
    (1..CRATES as u16).filter(|c| !NAMES[*c as usize].0.load(Relaxed).is_null())
}
/// Whatever stands for the value `old` in the names of crate `no` stands for `new` now. Nobody may read them meanwhile.
pub fn means(no: u16, old: Def, new: Def) {
    let (p, mask) = names_of(no);
    for i in 0..=mask {
        let e = unsafe { &mut *(p.add(i) as *mut NameSlot) };
        if e.key != 0 && e.val == old {
            e.val = new;
        }
    }
}

/// Which crates one can see, itself among them.
#[derive(Default, Clone)]
pub struct Sees {
    bits: Vec<u64>,
    /// In the order of their windows.
    pub list: Vec<u16>,
}
impl Sees {
    pub fn new(mut list: Vec<u16>) -> Self {
        list.sort_unstable();
        list.dedup();
        let mut bits = vec![1u64; 1];
        for i in &list {
            let k = *i as usize;
            bits.resize(bits.len().max(k / 64 + 1), 0);
            bits[k / 64] |= 1 << (k % 64);
        }
        Sees { bits, list }
    }
    #[inline]
    pub fn has(&self, no: u16) -> bool {
        self.bits.get(no as usize / 64).is_some_and(|b| b >> (no % 64) & 1 != 0)
    }
}

/// The lists of impls by trait and kind of type, and of trait items by name, in which all crates enter theirs. Those
/// of an image stay where they are until a crate adds to one of them.
pub struct Lists {
    pub impls: Names,
    pub lock: Mutex<()>,
}

impl G {
    /// The crate whose root module is `root`.
    pub fn crate_with(&self, root: u32) -> Option<&crate::Crate> {
        match self.win.no {
            0 => self.crates.iter().find(|c| c.root == root),
            _ => match crate_of_row(root) {
                // One of the library: these come first, and are few.
                0 => {
                    let n = self.crates.len().saturating_sub(self.sees.list.len());
                    self.crates[..n].iter().find(|c| c.root == root)
                }
                no => self.crate_number(no).filter(|c| c.root == root),
            },
        }
    }
    /// The crate with window `no`, itself or one below: these are at the end of the list, in the order of the numbers.
    pub fn crate_number(&self, no: u16) -> Option<&crate::Crate> {
        let l = &self.sees.list;
        let i = l.binary_search(&no).ok()?;
        self.crates.get((self.crates.len() + i).checked_sub(l.len())?)
    }
    /// Is type `t` a struct or enum of another crate, or one that is built in? In a project types have no order.
    pub fn older_type(&self, t: Ty) -> bool {
        match self.tys[(t & BASE) as usize] {
            Tk::Struct(a) | Tk::Enum(a) if self.win.no != 0 => a < self.base.adts,
            _ => t < self.base.tys,
        }
    }
    /// Is the row `i` of a table of items of a crate that this one may know?
    #[inline(always)]
    pub fn sees_item(&self, i: u32) -> bool {
        self.win.no == 0 || {
            let c = crate_of_row(i);
            c == 0 || self.sees.has(c)
        }
    }
    /// The numbers of all rows of `v` that there are for this crate.
    pub fn all<T: Copy>(&self, v: &VArr<T>) -> impl Iterator<Item = usize> + Clone + '_ {
        let parts: Vec<(usize, usize)> = if self.win.no == 0 || v.table == 0 {
            vec![(0, v.len())]
        } else {
            let of = |c: usize| ends()[c * TABLES + v.table as usize].load(Acquire);
            let first = |c: u16| crate_window(c).rows.0 as usize;
            std::iter::once((0, ground_len(v.table)))
                .chain(self.sees.list.iter().map(|c| (first(*c), of(*c as usize))))
                .collect()
        };
        parts.into_iter().flat_map(|p| p.0..p.1)
    }
    /// The macros of other crates that this one can see.
    pub fn macs_below(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        let n = self.base.macs as usize;
        self.all(&self.mac.defs).filter(move |i| *i < n)
    }
    /// The first impl in the list that begins with `c` (number + 1) that this crate sees, or 0.
    #[inline(always)]
    pub fn next_impl(&self, mut c: u32) -> u32 {
        while c != 0 && !self.sees_item(c - 1) {
            c = self.timpls[c as usize - 1].next;
        }
        c
    }
    /// The same for a list of trait items.
    #[inline(always)]
    pub fn next_item(&self, mut i: u32) -> u32 {
        while i != 0 && !self.sees_item(i - 1) {
            i = self.titems[i as usize - 1].next;
        }
        i
    }
    /// The first impl of `tr` for kind of type `h` (without `HEAD`), + 1, or 0.
    #[inline]
    pub fn first_impl(&self, tr: u32, h: u32) -> u32 {
        self.next_impl(self.names.get(TROWN | tr, HEAD | h).val)
    }
    /// The crate that has the token at `q`, by its number here; only in a project.
    pub fn crate_of_token(&self, q: u32) -> u16 {
        crate_of_piece(q)
    }
    /// All impls of trait `tr`, by number.
    pub fn impls_of(&self, tr: u32) -> Vec<u32> {
        let own = (self.base.timpls as usize..self.timpls.len())
            .filter(|i| self.timpls[*i].tr == tr)
            .map(|i| i as u32);
        let mut l = vec![];
        if self.win.no == 0 {
            l.extend((0..self.base.timpls).filter(|i| self.timpls[*i as usize].tr == tr));
        } else {
            static LIBRARY: std::sync::OnceLock<Vec<(u32, u32)>> = std::sync::OnceLock::new();
            let of = |x: &[(u32, u32)]| {
                let s = x.partition_point(|y| y.0 < tr);
                x[s..].iter().take_while(|y| y.0 == tr).map(|y| y.1).collect::<Vec<_>>()
            };
            l.extend(of(LIBRARY.get_or_init(|| by_trait(self, 0, ground_len(12)))));
            for c in self.sees.list.iter().filter_map(|c| crate::project::left(*c)) {
                l.extend(of(&c.by_trait));
            }
        }
        l.extend(own);
        l
    }
}
/// The impls from `a` up to `b`, each with its trait, in the order of these.
pub fn by_trait(g: &G, a: usize, b: usize) -> Vec<(u32, u32)> {
    let mut l: Vec<_> = (a..b).map(|i| (g.timpls[i].tr, i as u32)).collect();
    l.sort_unstable();
    l
}
/// Where the text of the next file goes, and its tokens: all crates of a project take from this.
pub fn space() -> [One<AtomicUsize>; 2] {
    static SPACE: std::sync::OnceLock<[One<AtomicUsize>; 2]> = std::sync::OnceLock::new();
    *SPACE.get_or_init(Default::default)
}
/// Takes `n` places for tokens of files, whole pieces, for crate `no`.
pub fn take_tokens(no: u16, n: usize) -> usize {
    let n = n.next_multiple_of(1 << PIECE);
    let at = space()[1].fetch_add(n, Relaxed);
    if at + n > crate::load::TOKS {
        fail(0, "too much source text");
    }
    note_pieces(no, at, n);
    at
}
/// The same for text, which need not be told apart.
pub fn take_text(n: usize) -> usize {
    let n = n.next_multiple_of(4096);
    let at = space()[0].fetch_add(n, Relaxed);
    if at + n > crate::load::MADE {
        fail(0, "too much source text");
    }
    at
}
/// The windows of all crates, by number; that of number 0 is the library. Memory that is not written is 0.
fn windows() -> *mut Window {
    static LIST: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LIST.get_or_init(|| reserve(CRATES * std::mem::size_of::<Window>()) as usize) as *mut Window
}
/// Adds the window number `w.no`, which nobody has asked for yet.
pub fn add_window(w: Window) {
    unsafe { windows().add(w.no as usize).write(w) };
}
#[inline]
pub fn crate_window(no: u16) -> &'static Window {
    unsafe { &*windows().add(no as usize) }
}
/// The end of the rows that crate `no` has filled in a table.
pub fn rows_end(no: u16, table: usize) -> usize {
    ends()[no as usize * TABLES + table].load(Relaxed)
}
/// Gives back the tokens of crate `no`, and what lies beside them.
pub fn clear_pieces(g: &G, no: u16) {
    let clear = |p: *const u32, i: usize| {
        if !p.is_null() {
            crate::util::clear(unsafe { p.add(i << PIECE) }, 4 << PIECE);
        }
    };
    for i in (0..PIECES.len()).filter(|i| PIECES[*i].load(Relaxed) == no) {
        clear(g.toks, i);
        if i << PIECE >= crate::load::X0 as usize {
            clear(*g.side, i);
            clear(*g.sources, i);
        } else {
            clear(g.syms.places.1, i);
        }
    }
}
/// Crate `no` has no rows any more.
pub fn forget_rows(no: u16) {
    for t in 0..TABLES {
        ends()[no as usize * TABLES + t].store(crate_window(no).rows.0 as usize, Relaxed);
    }
}
/// Nobody asks crate `no` for its names any more.
pub fn forget_names(no: u16) {
    let (p, mask) = names_of(no);
    NAMES[no as usize].0.store(std::ptr::null_mut(), Relaxed);
    if !p.is_null() {
        crate::util::clear(p, (mask + 1) * std::mem::size_of::<NameSlot>());
    }
}
/// How many rows the longest part of a table has that crate `no` has filled; 0 for none.
pub fn rows_used(no: u16) -> usize {
    let first = crate_window(no).rows.0 as usize;
    let of = |t: usize| ends()[no as usize * TABLES + t].load(Relaxed).saturating_sub(first);
    if no == 0 {
        0
    } else {
        (0..TABLES).map(of).max().unwrap()
    }
}
/// How many rows the library has in a table.
pub fn ground_len(table: u8) -> usize {
    ends()[table as usize].load(Relaxed)
}
pub fn set_ground_len(table: u8, n: usize) {
    ends()[table as usize].store(n, Relaxed);
}

/// The machine code of a project, made by whoever needs it first and used by all programs. A thread fills a buffer, a
/// `cg::Gen`, and seals it: from then on it never changes, and others may read it. Its place in the list is known from
/// the beginning.
pub struct Codes {
    list: AtomicUsize,
    n: AtomicUsize,
    /// Numbers of buffers that were given back.
    empty: Mutex<Vec<usize>>,
    sealed: Vec<std::sync::atomic::AtomicBool>,
}
const BUFFERS: usize = 1 << 16;
impl Default for Codes {
    fn default() -> Self {
        Codes {
            list: AtomicUsize::new(0),
            n: AtomicUsize::new(0),
            empty: Default::default(),
            sealed: (0..BUFFERS).map(|_| Default::default()).collect(),
        }
    }
}
impl Codes {
    fn list<C>(&self) -> *mut C {
        let p = self.list.load(Acquire);
        if p != 0 {
            return p as *mut C;
        }
        let new = reserve(BUFFERS * std::mem::size_of::<C>()) as usize;
        match self.list.compare_exchange(0, new, AcqRel, Acquire) {
            Ok(_) => new as *mut C,
            Err(p) => p as *mut C,
        }
    }
    /// The place of a buffer that is begun now.
    pub fn place(&self) -> usize {
        if let Some(i) = self.empty.lock().unwrap().pop() {
            return i;
        }
        let i = self.n.fetch_add(1, AcqRel);
        if i >= BUFFERS {
            fail(0, "the project is too big: too many pieces of machine code");
        }
        i
    }
    pub fn seal<C: crate::cg::Gen>(&self, i: usize, mut c: C) {
        c.settle();
        unsafe { self.list::<C>().add(i).write(c) };
        self.sealed[i].store(true, Release);
    }
    /// Nobody needs the code in buffer `i` any more.
    pub fn free<C: crate::cg::Gen>(&self, i: usize) {
        self.sealed[i].store(false, Release);
        let c = unsafe { self.list::<C>().add(i).read() };
        free_code(c.code().p, c.code().n);
        drop(c);
        self.empty.lock().unwrap().push(i);
    }
    pub fn count(&self) -> usize {
        self.n.load(Acquire)
    }
    pub fn is_sealed(&self, i: usize) -> bool {
        self.sealed[i].load(Acquire)
    }
    /// All of them. Only those that are sealed may be looked at.
    pub fn all<C>(&self) -> &'static [C] {
        unsafe { std::slice::from_raw_parts(self.list::<C>(), self.n.load(Acquire)) }
    }
}
/// What is known of the code of an instance: its state, and once it is made what it refers to.
#[derive(Clone, Copy)]
pub struct Made {
    /// 0: nobody has begun, 1: it is being made, 2: its batch and `calls` are there.
    pub state: u32,
    pub first: u32,
    pub n: u32,
}

/// Which fns and closures have taken in the body of which others, or have looked at it to say that they do not.
pub struct Taken {
    by: [Mutex<std::collections::HashMap<u32, Vec<u32>, Bh>>; 64],
}
impl Default for Taken {
    fn default() -> Self {
        Taken { by: std::array::from_fn(|_| Default::default()) }
    }
}
impl Taken {
    /// `by` has read the body of `f`.
    pub fn note(&self, f: u32, by: u32) {
        let mut l = self.by[f as usize & 63].lock().unwrap();
        let l = l.entry(f).or_default();
        if !l.contains(&by) {
            l.push(by);
        }
    }
    /// Forgets those that are `gone`.
    pub fn forget(&self, gone: impl Fn(u32) -> bool) {
        for l in &self.by {
            l.lock().unwrap().retain(|f, by| {
                by.retain(|x| !gone(*x));
                !gone(*f) && !by.is_empty()
            });
        }
    }
    /// Those in `l`, and all whose code depends on them.
    pub fn with(&self, l: impl Iterator<Item = u32>) -> std::collections::HashSet<u32> {
        let mut all: std::collections::HashSet<u32> = l.collect();
        let mut todo: Vec<u32> = all.iter().copied().collect();
        while let Some(f) = todo.pop() {
            for by in self.by[f as usize & 63].lock().unwrap().get(&f).into_iter().flatten() {
                if all.insert(*by) {
                    todo.push(*by);
                }
            }
        }
        all
    }
}

/// Where machine code is that others use: the memory, how much of it was ever used, and what of that is free, by place.
struct Kept {
    p: usize,
    used: usize,
    free: std::collections::BTreeMap<usize, usize>,
}
static KEPT: Mutex<Kept> = Mutex::new(Kept { p: 0, used: 0, free: std::collections::BTreeMap::new() });
/// Keeps a piece of machine code until `free_code`.
pub fn keep_code(b: &[u8]) -> *mut u8 {
    const ROOM: usize = 4 << 30;
    let n = b.len().next_multiple_of(64);
    let (p, i) = {
        let mut k = KEPT.lock().unwrap();
        if k.p == 0 {
            k.p = reserve(ROOM) as usize;
        }
        // The first that is large enough.
        let i = match k.free.iter().find(|x| *x.1 >= n).map(|x| (*x.0, *x.1)).filter(|_| n != 0) {
            Some((i, size)) => {
                k.free.remove(&i);
                if size > n {
                    k.free.insert(i + n, size - n);
                }
                i
            }
            None => {
                k.used += n;
                k.used - n
            }
        };
        (k.p, i)
    };
    if i + n > ROOM {
        fail(0, "the project is too big: too much machine code");
    }
    unsafe {
        let to = (p + i) as *mut u8;
        std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len());
        to
    }
}
/// How many MB of machine code there were at most, and how much room is free there.
pub fn code_kept() -> [usize; 2] {
    let k = KEPT.lock().unwrap();
    [k.used >> 20, k.free.values().sum::<usize>() >> 20]
}
/// Gives back what `keep_code` has returned for `n` bytes.
fn free_code(p: *mut u8, n: usize) {
    let mut n = n.next_multiple_of(64);
    let mut k = KEPT.lock().unwrap();
    // The code of an image is elsewhere.
    let Some(mut i) = (p as usize).checked_sub(k.p).filter(|i| n != 0 && *i < k.used) else {
        return;
    };
    if let Some(m) = k.free.remove(&(i + n)) {
        n += m;
    }
    if let Some((a, m)) = k.free.range(..i).next_back().map(|x| (*x.0, *x.1)).filter(|x| x.0 + x.1 == i) {
        k.free.remove(&a);
        (i, n) = (a, m + n);
    }
    k.free.insert(i, n);
}
