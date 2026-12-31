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
use crate::limits::{self, end, Shared};
use crate::memory::{kept_rows, reserve, Stretch};
use crate::{glob::*, util::*};
use std::ops::Deref;
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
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
/// Items have at most this many numbers: modules are told from other scopes by the bits above, see `side::DefinedIn`.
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
    ENDS.get_or_init(|| kept_rows(CRATES * TABLES))
}
/// The part of the tables that a crate may fill. `no`: its number, 0 for a compilation alone.
#[derive(Clone, Copy, Default, Debug)]
pub struct Window {
    pub no: u16,
    pub rows: (u32, u32),
    /// The number of the first go of this crate.
    pub first: u16,
}
impl Window {
    /// The first row that is not the library's: all below were there before the project.
    pub fn first_row(&self) -> u32 {
        crate_window(1).rows.0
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
    pub fn of<T, K>(&self, v: &VArr<T, K>, table: u8) -> VArr<T, K> {
        debug_assert!((table as usize) < TABLES && table != 0);
        if v.cap() < self.rows.1 as usize {
            fail(0, "the program is too big: a table has no room for one more crate");
        }
        // SAFETY: `claim` gives these rows to this crate only.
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
/// The place of the crate with each window among all of the project, by their names. Windows are given out as crates
/// begin, which is another order each time: nothing that others can see may follow it.
static RANKS: [AtomicU32; CRATES] = [const { AtomicU32::new(0) }; CRATES];
pub fn set_rank(no: u16, rank: u32) {
    RANKS[no as usize].store(rank, Release);
}
/// For sorting rows of a table of items: a crate has its own always in the same order.
pub fn steady(row: u32) -> (u32, u32) {
    let no = crate_of_row(row);
    (RANKS[no as usize].load(Acquire), row - if no == 0 { 0 } else { crate_window(no).rows.0 })
}

/// Which crates one can see, itself among them.
#[derive(Default, Clone)]
pub struct Sees {
    bits: Vec<u64>,
    /// In the order of `RANKS`, itself last.
    pub list: Vec<u16>,
    /// Where each is in `list`, by its window.
    place: Vec<u16>,
}
impl Sees {
    /// Those that crate `own` sees.
    pub fn new(mut list: Vec<u16>, own: u16) -> Self {
        list.retain(|no| *no != own);
        list.sort_unstable_by_key(|no| (RANKS[*no as usize].load(Acquire), *no));
        list.dedup();
        list.push(own);
        let most = *list.iter().max().unwrap() as usize;
        let (mut bits, mut place) = (vec![0u64; most / 64 + 1], vec![u16::MAX; most + 1]);
        bits[0] = 1;
        for (i, no) in list.iter().enumerate() {
            let k = *no as usize;
            bits[k / 64] |= 1 << (k % 64);
            place[k] = i as u16;
        }
        Sees { bits, list, place }
    }
    /// Where crate `no` is in `list`.
    pub fn place(&self, no: u16) -> Option<usize> {
        self.place.get(no as usize).filter(|i| **i != u16::MAX).map(|i| *i as usize)
    }
    #[inline]
    pub fn has(&self, no: u16) -> bool {
        self.bits.get(no as usize / 64).is_some_and(|b| b >> (no % 64) & 1 != 0)
    }
}

/// How many lists of impls there may be in a project, one for each trait and kind of type of each reading of a crate:
/// with a third more places, to look for them does not take long.
pub const IMPLS: usize = 3 << 17;
/// The lists of impls by trait and kind of type, and of trait items by name, in which all crates enter theirs. Those
/// of an image stay where they are until a crate adds to one of them.
pub struct Lists {
    pub impls: Names,
    pub lock: Mutex<()>,
}

impl G {
    /// The crate whose root module is `root`.
    pub fn crate_with(&self, root: ModId) -> Option<&crate::Crate> {
        match self.win.no {
            0 => self.crates.iter().find(|c| c.root == root),
            _ => match crate_of_row(root.bits()) {
                // One of the library: these come first, and are few.
                0 => {
                    let n = self.crates.len().saturating_sub(self.sees.list.len());
                    self.crates[..n].iter().find(|c| c.root == root)
                }
                no => self.crate_number(no).filter(|c| c.root == root),
            },
        }
    }
    /// The crate with window `no`, itself or one below: these are at the end of the list, in the order of `sees`.
    pub fn crate_number(&self, no: u16) -> Option<&crate::Crate> {
        let i = self.sees.place(no)?;
        self.crates.get((self.crates.len() + i).checked_sub(self.sees.list.len())?)
    }
    /// Is type `t` a struct or enum of another crate, or one that is built in? In a project types have no order.
    pub fn older_type(&self, t: Ty) -> bool {
        match self.kind(t) {
            Tk::Struct(a) | Tk::Enum(a) if self.in_project() => a < self.base.adts,
            _ => t.term().number() < self.base.tys,
        }
    }
    /// Are there other crates in the same tables? Not the same as `win.no != 0`: window 0 is a crate that is compiled
    /// alone, or the library in a project, as which its bodies are read. That one sees nothing but itself.
    #[inline(always)]
    pub fn in_project(&self) -> bool {
        self.lists.is_some()
    }
    /// Is the row `i` of a table of items of a crate that this one may know?
    #[inline(always)]
    pub fn sees_item(&self, i: u32) -> bool {
        !self.in_project() || {
            let c = crate_of_row(i);
            c == 0 || self.sees.has(c)
        }
    }
    /// The numbers of all rows of `v` that there are for this crate.
    pub fn all<T, K: Key + 'static>(&self, v: &VArr<T, K>) -> impl Iterator<Item = K> + Clone + '_ {
        let parts: Vec<(usize, usize)> = if self.win.no == 0 || v.table == 0 {
            vec![(0, v.len())]
        } else {
            let of = |c: usize| ends()[c * TABLES + v.table as usize].load(Acquire);
            let first = |c: u16| crate_window(c).rows.0 as usize;
            std::iter::once((0, ground_len(v.table)))
                .chain(self.sees.list.iter().map(|c| (first(*c), of(*c as usize))))
                .collect()
        };
        parts.into_iter().flat_map(|p| (p.0..p.1).map(K::of_row))
    }
    /// The macros of other crates that this one can see.
    pub fn macs_below(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        let n = self.base.macs as usize;
        self.all(&self.mac.defs).filter(move |i| *i < n)
    }
    /// Does this crate see impl `c`, as things are now?
    #[inline(always)]
    pub fn sees_impl(&self, c: TImplId) -> bool {
        self.sees_item(c.bits()) && (!self.timpls[c].shown || self.sees_copy(c))
    }
    /// The same of the copy of an impl for what is behind an opaque type.
    #[cold]
    #[inline(never)]
    fn sees_copy(&self, c: TImplId) -> bool {
        crate::fail::shown()
            && if self.in_project() {
                crate_of_row(c.bits()) == self.win.no
            } else {
                c >= self.base.timpls
            }
    }
    /// What a link leads to: that impl, or the first one behind it in its list that this crate sees.
    #[inline(always)]
    pub fn seen_impl(&self, link: u32) -> Option<TImplId> {
        let mut c = Maybe::<TImplId>::of_bits(link).get()?;
        while !self.sees_impl(c) {
            c = Maybe::of_bits(self.impl_links.row(c).get()).get()?;
        }
        Some(c)
    }
    /// The one behind impl `c` in its list that this crate sees.
    #[inline(always)]
    pub fn next_impl(&self, c: TImplId) -> Option<TImplId> {
        self.seen_impl(self.impl_links.row(c).get())
    }
    /// The same for a list of trait items.
    #[inline(always)]
    fn seen_item(&self, mut i: u32) -> u32 {
        while i != 0 && !self.sees_item(i - 1) {
            i = self.item_links.row((i - 1) as usize).get();
        }
        i
    }
    #[inline(always)]
    pub fn next_item(&self, i: u32) -> u32 {
        self.seen_item(self.item_links.row((i - 1) as usize).get())
    }
    /// The first item of a trait that is called `name`, + 1, or 0.
    #[inline(always)]
    pub fn first_item(&self, name: u32) -> u32 {
        self.seen_item(self.tsym.row(name as usize).get())
    }
    /// The first impl of `tr` for kind of type `h` (without `HEAD`).
    #[inline]
    pub fn first_impl(&self, tr: TraitId, h: u32) -> Option<TImplId> {
        self.seen_impl(self.names.listed(tr, HEAD | h).1)
    }
    /// The crate that has the token at `q`, by its number here; only in a project.
    pub fn crate_of_token(&self, q: u32) -> u16 {
        crate_of_piece(q)
    }
    /// All impls that this crate sees, as things are now, also those that are in no list.
    pub fn all_impls(&self) -> impl Iterator<Item = TImplId> + Clone + '_ {
        self.all(&self.timpls).filter(|i| self.sees_impl(*i))
    }
    /// All impls of trait `tr`, by number.
    pub fn impls_of(&self, tr: TraitId) -> Vec<TImplId> {
        let own = self.own_timpls().filter(|i| self.timpls[*i].tr == tr);
        let mut l = vec![];
        if self.win.no == 0 {
            l.extend(TImplId::at(0).run(self.base.timpls.bits()).filter(|i| self.timpls[*i].tr == tr));
        } else {
            static LIBRARY: std::sync::OnceLock<Vec<(TraitId, TImplId)>> = std::sync::OnceLock::new();
            let of = |x: &[(TraitId, TImplId)]| {
                let s = x.partition_point(|y| y.0 < tr);
                x[s..].iter().take_while(|y| y.0 == tr).map(|y| y.1).collect::<Vec<_>>()
            };
            l.extend(of(LIBRARY.get_or_init(|| by_trait(self, 0, ground_len(12)))));
            for c in self.left_below() {
                l.extend(of(&c.by_trait));
            }
        }
        l.extend(own);
        l.retain(|i| self.sees_impl(*i));
        l
    }
}
/// The impls from `a` up to `b`, each with its trait, in the order of these.
pub fn by_trait(g: &G, a: usize, b: usize) -> Vec<(TraitId, TImplId)> {
    let mut l: Vec<_> = (a..b).map(TImplId::new).map(|i| (g.timpls[i].tr, i)).collect();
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
    if at + n > end(Shared::Tokens) {
        limits::is_full("too much source text");
    }
    note_pieces(no, at, n);
    at
}
/// The same for text, which need not be told apart.
pub fn take_text(n: usize) -> usize {
    let n = n.next_multiple_of(4096);
    let at = space()[0].fetch_add(n, Relaxed);
    if at + n > end(Shared::Text) {
        limits::is_full("too much source text");
    }
    at
}
/// The windows of all crates, by number; that of number 0 is the library.
static WINDOWS: [ToldRef<Window>; CRATES] = [const { ToldRef::NOTHING }; CRATES];
/// Adds the window number `w.no`, which nobody has asked for yet.
pub fn add_window(w: Window) {
    WINDOWS[w.no as usize].set(Box::leak(Box::new(w)));
}
#[inline]
pub fn crate_window(no: u16) -> &'static Window {
    static NOTHING: Window = Window { no: 0, rows: (0, 0), first: 0 };
    WINDOWS[no as usize].get().unwrap_or(&NOTHING)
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
/// Has crate `no` come to the end of its rows in some table? Then what it has found is of no use. `spare`: so many have
/// to be left, for what is made while its bodies are read.
pub fn is_full(no: u16, spare: usize) -> bool {
    if no == 0 {
        return false;
    }
    let end = crate_window(no).rows.1 as usize;
    (0..TABLES).any(|t| ends()[no as usize * TABLES + t].load(Relaxed) + spare >= end)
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
    sealed: Vec<std::sync::atomic::AtomicBool>,
    /// Is the code of the image there, which is the first?
    begun: std::sync::Once,
}
pub const BUFFERS: usize = 1 << 16;
impl Default for Codes {
    fn default() -> Self {
        Codes {
            list: AtomicUsize::new(0),
            n: AtomicUsize::new(0),
            sealed: (0..BUFFERS).map(|_| Default::default()).collect(),
            begun: std::sync::Once::new(),
        }
    }
}
impl Codes {
    fn list<C>(&self) -> *mut C {
        let p = self.list.load(Acquire);
        if p != 0 {
            return p as *mut C;
        }
        let new = reserve(BUFFERS * std::mem::size_of::<C>()).start() as usize;
        match self.list.compare_exchange(0, new, AcqRel, Acquire) {
            Ok(_) => new as *mut C,
            Err(p) => p as *mut C,
        }
    }
    /// `first` puts the code of the image there, once, before anybody asks for a place.
    pub fn begin(&self, first: impl FnOnce()) {
        self.begun.call_once(first);
    }
    /// The place of a buffer that is begun now.
    pub fn place(&self) -> usize {
        let i = self.n.fetch_add(1, AcqRel);
        if i >= end(Shared::Buffers) {
            // `all` has none that is not there.
            self.n.store(i.min(BUFFERS), Release);
            limits::is_full("the project is too big: too many pieces of machine code");
        }
        i
    }
    pub fn seal<C: crate::cg::Gen>(&self, i: usize, mut c: C) {
        c.settle();
        // SAFETY: the caller got place `i` from `place`, for which there is room, and nobody looks at it yet.
        unsafe { self.list::<C>().add(i).write(c) };
        self.sealed[i].store(true, Release);
    }
    pub fn is_sealed(&self, i: usize) -> bool {
        self.sealed[i].load(Acquire)
    }
    /// All of them. Only those that are sealed may be looked at.
    pub fn all<C>(&self) -> &'static [C] {
        // SAFETY: there is room for so many. As the caller says, one that is not sealed is not looked at.
        unsafe { std::slice::from_raw_parts(self.list::<C>(), self.n.load(Acquire)) }
    }
}
/// The code of instance `.1` is for this thread to make. If it does not, or unwinds, it is as if nobody had begun:
/// others wait for that code, and the next build needs it.
pub struct Making<'a>(&'a Stages, u32);
impl Making<'_> {
    /// `calls`: where `G::calls` has what the code refers to.
    pub fn end(self, calls: std::ops::Range<usize>) {
        self.0.end(self.1, calls);
        std::mem::forget(self);
    }
}
impl Drop for Making<'_> {
    fn drop(&mut self) {
        self.0.forget(self.1);
    }
}
/// How far the code of an instance is.
pub enum Stage {
    Nobody,
    Making,
    /// Its batch is there, and what it refers to: this part of `G::calls`.
    Made(std::ops::Range<usize>),
}
/// The stage of each instance. Many threads ask and tell: each is one word, so that nobody sees half of what is told.
pub struct Stages(VArr<AtomicU64>);
impl Stages {
    const MAKING: u64 = 1;
    const MADE: u64 = 2;
    /// `rows`: all 0.
    pub fn over(rows: VArr<AtomicU64>) -> Stages {
        Stages(rows)
    }
    /// The same stages, for another program.
    pub fn shared(&self) -> Stages {
        Stages(self.0.shared())
    }
    /// The stages of as many instances, with nothing begun.
    pub fn another(&self) -> Stages {
        Stages(VArr::new(self.0.cap()))
    }
    fn at(&self, i: u32) -> &AtomicU64 {
        self.0.row(i as usize)
    }
    fn read(word: u64) -> Stage {
        match word {
            0 => Stage::Nobody,
            Self::MAKING => Stage::Making,
            _ => {
                let first = (word >> 34) as usize;
                Stage::Made(first..first + (word >> 2) as u32 as usize)
            }
        }
    }
    pub fn of(&self, i: u32) -> Stage {
        Self::read(self.at(i).load(SeqCst))
    }
    /// The stage that it has, `Making` or `Made`; or it is for the caller to make now.
    pub fn begin(&self, i: u32) -> Result<Making<'_>, Stage> {
        match self.at(i).compare_exchange(0, Self::MAKING, SeqCst, SeqCst) {
            Ok(_) => Ok(Making(self, i)),
            Err(word) => Err(Self::read(word)),
        }
    }
    fn end(&self, i: u32, calls: std::ops::Range<usize>) {
        assert!(calls.end <= 1 << 30);
        let word = (calls.start as u64) << 34 | (calls.len() as u64) << 2 | Self::MADE;
        self.at(i).store(word, SeqCst);
    }
    /// The code is not right any more.
    pub fn forget(&self, i: u32) {
        self.at(i).store(0, SeqCst);
    }
}
#[test]
fn a_stage_is_told_as_a_whole() {
    let l = Stages::over(VArr::new(8));
    assert!(matches!(l.of(3), Stage::Nobody));
    let making = l.begin(3).ok().unwrap();
    assert!(matches!(l.begin(3), Err(Stage::Making)) && matches!(l.of(4), Stage::Nobody));
    drop(making);
    assert!(matches!(l.of(3), Stage::Nobody));
    l.begin(3).ok().unwrap().end(2..3);
    for r in [0..0, 7..7, 5..9, (1 << 30) - 1..1 << 30, 0..1 << 30] {
        l.shared().end(3, r.clone());
        assert!(matches!(l.of(3), Stage::Made(x) if x == r) && matches!(l.begin(3), Err(Stage::Made(x)) if x == r));
    }
    l.forget(3);
    assert!(matches!(l.of(3), Stage::Nobody) && matches!(l.another().of(3), Stage::Nobody));
}

/// Which fns and closures have taken in the body of which others, or have looked at it to say that they do not.
pub struct Taken {
    by: [Mutex<std::collections::HashMap<CallableBits, Vec<CallableBits>, Bh>>; 64],
}
impl Default for Taken {
    fn default() -> Self {
        Taken { by: std::array::from_fn(|_| Default::default()) }
    }
}
impl Taken {
    /// `by` has read the body of `f`.
    pub fn note(&self, f: CallableBits, by: CallableBits) {
        let mut l = self.by[f.bits() as usize & 63].lock().unwrap();
        let l = l.entry(f).or_default();
        if !l.contains(&by) {
            l.push(by);
        }
    }
    /// Those in `l`, and all whose code depends on them.
    pub fn with(&self, l: impl Iterator<Item = CallableBits>) -> std::collections::HashSet<CallableBits> {
        let mut all: std::collections::HashSet<CallableBits> = l.collect();
        let mut todo: Vec<CallableBits> = all.iter().copied().collect();
        while let Some(f) = todo.pop() {
            for by in self.by[f.bits() as usize & 63].lock().unwrap().get(&f).into_iter().flatten() {
                if all.insert(*by) {
                    todo.push(*by);
                }
            }
        }
        all
    }
}

/// How many bytes of machine code there may be.
pub const CODE: usize = 4 << 30;
/// Keeps a piece of machine code as long as the process lives.
pub fn keep_code(b: &[u8]) -> Stretch {
    static AT: std::sync::OnceLock<(Stretch, AtomicUsize)> = std::sync::OnceLock::new();
    let (all, at) = AT.get_or_init(|| (reserve(CODE), AtomicUsize::new(0)));
    let n = b.len().next_multiple_of(64);
    let i = at.fetch_add(n, Relaxed);
    if i + n > end(Shared::Code) {
        limits::is_full("the project is too big: too much machine code");
    }
    all.put(i, b);
    all.cut(i, b.len())
}
