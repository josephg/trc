//! The table of symbols: a number for each name.
use super::{s, PRE};
use crate::{limits, memory::rows, shared::One, util::*};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// Symbols that macros may add, see `Syms::fresh`.
const FRESH: usize = 1 << 25;

/// More threads than ever enter a symbol at the same time.
const AT_ONCE: usize = 1 << 10;

/// Lock-free symbol table in levels, each four times the size of the one before. A name lives within `WIN` slots of its
/// home, in the first level where these are not all taken by others. Slots are never freed, so all threads agree on
/// where that is, and nothing ever moves. Names of up to 8 bytes are their own key (exact); longer ones use a 63-bit
/// hash with the top bit set. Ids are dense but schedule-dependent: never order by them.
pub struct Syms {
    tabs: [Level; LEVELS],
    /// Every new name writes this, every name read needs the fields around it.
    next: One<Alone<AtomicU32>>,
    pub names: VArr<u32>,
    /// So many symbols there may be: the tables of `G` with a row for each have no room for more.
    most: usize,
    /// The keys of the names from `first` on, those that are new here; 0 for one that is in no table. An image has
    /// them, and to look for them in the table would touch all of it.
    keys: VArr<u64>,
    first: u32,
    /// How many names of images are in the table, as they occur here; and whether any name is in a level behind the
    /// first.
    again: AtomicU32,
    deep: AtomicBool,
    /// The symbols of images. Asked only about names that are new here.
    old: Vec<crate::image::OldSyms>,
    /// `G::patsym`, and the names with `DROPS` that occur here.
    marks: Option<VArr<crate::told::Told<u8>>>,
    pub drops: Mutex<Vec<u32>>,
    /// Was there a `MACID`?
    pub macs: AtomicBool,
    /// The names that are written `r#name` somewhere, here or below: a bit for each, `raw_bit`, which others may share.
    pub raws: One<AtomicU64>,
    /// Was there a `macro_rules` within brackets?
    pub rules: AtomicBool,
    /// Was there an `include!` within brackets?
    pub includes: AtomicBool,
    /// Where those are: addresses of the tokens. Some may be there twice, or not be there any more, as a chunk may be
    /// lexed again.
    pub spots: Mutex<Vec<usize>>,
    /// Room for names that are not in the source as they should be, where macros put their text: how much of it is
    /// used, and all text up to its end.
    room: Option<One<Alone<AtomicUsize>>>,
    text: Option<crate::atoms::Text>,
    /// Edition 2021 or later: names directly before a literal or `#` are reserved.
    pub strict: bool,
    /// Edition 2015: `async`, `await` and `try` are no keywords.
    pub e15: bool,
    /// Edition 2024, where `'gen` is none.
    pub e24: bool,
    /// For each 64 bytes of source what tells which token is where, see `Lexer::note_block`.
    pub blocks: &'static [AtomicU32],
    /// With `-g`: the tokens of the program, and for each of those where it is in the source, or 0 if it is in that of
    /// an image. Else null.
    pub places: (usize, &'static [AtomicU32]),
}

#[repr(C, align(16))]
struct Slot {
    key: AtomicU64,
    /// Its number and one more: 0 as long as that is not known.
    id: AtomicU32,
}

/// As many homes as a power of two, and `WIN` slots more.
#[derive(Clone, Copy)]
struct Level(&'static [Slot]);

crate::zeroed! {
    Slot { key id }
}
impl Level {
    #[inline(always)]
    fn homes(self) -> u64 {
        self.0.len() as u64 - WIN
    }
    /// The slots where the name with `key` may be.
    #[inline(always)]
    fn near(self, key: u64) -> &'static [Slot] {
        let i = (home(key) & (self.homes() - 1)) as usize;
        &self.0[i..i + WIN as usize]
    }
}

impl Slot {
    /// The number of the name whose key is there. Another thread may be entering it: the number comes after the key.
    #[inline(always)]
    fn number(&self) -> u32 {
        loop {
            let id = self.id.load(Acquire);
            if id != 0 {
                return id - 1;
            }
            std::hint::spin_loop();
        }
    }
}

const LEVELS: usize = 5;

const WIN: u64 = 16;

/// From the top bytes of the product: a bit of it depends only on the bits of the key below it, and the end of a name
/// is at the top of the key.
#[inline]
fn home(key: u64) -> u64 {
    key.wrapping_mul(0x9E37_79B9_7F4A_7C15).swap_bytes()
}

impl Syms {
    fn levels(cap: usize) -> [Level; LEVELS] {
        // One reservation: levels that are not needed cost nothing.
        let at = |i: usize| cap * ((1 << (2 * i)) - 1) / 3 + i * WIN as usize;
        let all = rows(at(LEVELS));
        std::array::from_fn(|i| Level(&all[at(i)..at(i + 1)]))
    }
    /// Are there more names than was thought? The table still works, but gets slow.
    pub fn crowded(&self) -> bool {
        // Those of the images are not in it, but for the ones that occur.
        let there = self.count() as u64 - self.first as u64 + self.again.load(Relaxed) as u64;
        !crate::project::on() && there * 4 > (self.tabs[0].homes() - 1) * 3
    }
    /// Is it as small as it gets? With several threads there is little time to notice that it is crowded.
    pub fn small(&self) -> bool {
        !crate::project::on() && self.tabs[0].homes() - 1 < 4096
    }
    /// Makes it larger, while nobody else uses it. Numbers stay.
    pub fn grow(&mut self) {
        let new = Self::levels(self.tabs[0].homes() as usize * 8);
        let old = std::mem::replace(&mut self.tabs, new);
        // To look whether a level is empty touches all of its memory, which else nobody has: four times as much as the
        // one before.
        let levels = if self.deep.swap(false, Relaxed) { LEVELS } else { 1 };
        for level in &old[..levels] {
            let mut any = false;
            for s in level.0 {
                let (key, id) = (s.key.load(Relaxed), s.id.load(Relaxed));
                if key == 0 {
                    continue;
                }
                any = true;
                let (level, e) = self
                    .tabs
                    .iter()
                    .enumerate()
                    .find_map(|(level, slots)| {
                        let free = slots.near(key).iter().find(|s| s.key.load(Relaxed) == 0);
                        free.map(|s| (level, s))
                    })
                    .unwrap_or_else(|| limits::is_full("too many names"));
                if level != 0 {
                    self.deep.store(true, Relaxed);
                }
                e.key.store(key, Relaxed);
                e.id.store(id, Relaxed);
            }
            // Then the levels after it are empty too.
            if !any {
                break;
            }
        }
    }
    pub fn new(src_len: usize, old: usize) -> Self {
        // Large files have a name per 500 bytes and more, those of 1 MB one per 400, small ones written by hand one per
        // 130. Room to spare costs a few page faults, too little a second probe for some names.
        let rows = old + src_len + (1 << 24);
        let t = Syms {
            most: if crate::project::on() {
                rows.max(crate::shared::ITEMS)
            } else {
                rows
            },
            tabs: Self::levels(
                (src_len / 400)
                    .max(if crate::project::on() { 1 << 18 } else { 4096 })
                    .next_power_of_two(),
            ),
            next: One::new(Alone(AtomicU32::new(0))),
            names: VArr::new(old + src_len + PRE.len() + 2 + FRESH),
            keys: VArr::new(src_len + PRE.len() + 2 + FRESH),
            first: 0,
            again: 0.into(),
            deep: false.into(),
            old: vec![],
            marks: None,
            drops: Default::default(),
            macs: false.into(),
            raws: One::new(0.into()),
            rules: false.into(),
            includes: false.into(),
            spots: Default::default(),
            room: None,
            text: None,
            strict: true,
            e24: false,
            e15: false,
            blocks: &[],
            places: (0, &[]),
        };
        t
    }
    pub fn text_at(&mut self, room: One<Alone<AtomicUsize>>, src: crate::atoms::Text, strict: bool) {
        (self.room, self.text, self.strict) = (Some(room), Some(src), strict);
    }
    /// The same symbols for another crate, with what is only of that. The table stays where it is, see `crowded`.
    pub fn for_other(&self) -> Self {
        Syms {
            tabs: self.tabs,
            next: self.next,
            names: self.names.shared(),
            keys: self.keys.shared(),
            first: self.first,
            again: self.again.load(Relaxed).into(),
            deep: self.deep.load(Relaxed).into(),
            old: self.old.clone(),
            marks: self.marks.as_ref().map(|m| m.shared()),
            drops: Default::default(),
            macs: self.macs.load(Relaxed).into(),
            raws: self.raws,
            rules: false.into(),
            includes: false.into(),
            spots: Default::default(),
            room: self.room,
            text: self.text,
            blocks: self.blocks,
            places: self.places,
            ..*self
        }
    }
    /// The names that the compiler knows, with their fixed numbers.
    pub fn known(&self) {
        for (i, n) in PRE.iter().enumerate() {
            let mut b = [0u8; 40];
            b[..n.len()].copy_from_slice(n.as_bytes());
            assert_eq!(self.intern(key_of(&b, 0, n.len()), 0), i as u32);
        }
    }
    /// The symbols of an image keep their numbers; new ones go behind.
    pub fn stand_on(&mut self, n: usize, l: Vec<crate::image::OldSyms>, marks: VArr<crate::told::Told<u8>>) {
        self.next.0.store(n as u32, Relaxed);
        self.first = n as u32;
        self.old = l;
        self.marks = Some(marks);
    }
    /// The first name that is new here, and the keys from it on.
    pub fn new_keys(&self) -> (usize, &[u64]) {
        let n = self.first as usize;
        (n, self.keys.first(self.count() - n))
    }
    pub fn count(&self) -> usize {
        self.next.0.load(Relaxed) as usize
    }
    /// A symbol that is not in the table, for text made by a macro at `off`. The caller knows how many others there
    /// are.
    pub fn fresh(&self, off: u32) -> Option<u32> {
        let id = self.next.0.fetch_add(1, Relaxed);
        if id as usize >= self.end() {
            return None;
        }
        self.names.set(id as usize, off);
        Some(id)
    }
    /// A name that is not in the source as it should be.
    #[cold]
    pub fn intern_made(&self, name: &str) -> u32 {
        let (room, text) = self.room.zip(self.text).expect("set by `text_at`");
        let at = room.0.fetch_add(name.len() + 16, Relaxed);
        if at + name.len() + 128 > text.len().min(limits::end(limits::Shared::MadeText)) {
            limits::is_full("too many names that are not in NFC");
        }
        text.put(at, name.as_bytes());
        self.intern(key_of(format!("{name}\0\0\0\0\0\0\0\0").as_bytes(), 0, name.len()), at as u32)
    }
    #[inline]
    pub fn intern(&self, key: u64, off: u32) -> u32 {
        self.probe(self.tabs[0], key, off).unwrap_or_else(|| self.higher(key, off))
    }
    /// Looks through the slots where it may be in this level, and enters the name if one is free.
    #[inline(always)]
    fn probe(&self, level: Level, key: u64, off: u32) -> Option<u32> {
        let (slots, mut i) = (level.near(key), 0);
        while let Some(s) = slots.get(i) {
            let cur = s.key.load(Acquire);
            if cur == key {
                let id = s.number();
                debug_assert!(self.same(id, off), "two names have the same hash");
                return Some(id);
            }
            if cur == 0 {
                // Before the place is taken: others wait for the number of a name that is there.
                if self.count() + AT_ONCE > self.end() {
                    limits::is_full("too many names");
                }
                if s.key.compare_exchange(0, key, AcqRel, Acquire).is_err() {
                    continue;
                }
                if !self.old.is_empty() {
                    if let Some(id) = self.older(key) {
                        if self
                            .marks
                            .as_ref()
                            .is_some_and(|m| m.row(id as usize).peek() & crate::glob::DROPS != 0)
                        {
                            self.drops.lock().unwrap().push(id);
                        }
                        s.id.store(id + 1, Release);
                        self.again.fetch_add(1, Relaxed);
                        return Some(id);
                    }
                }
                let id = self.next.0.fetch_add(1, Relaxed);
                self.names.set(id as usize, off);
                self.keys.set((id - self.first) as usize, key);
                s.id.store(id + 1, Release);
                return Some(id);
            }
            i += 1;
        }
        None
    }
    /// For the build with assertions: names are told apart by hash alone, so is the text of symbol `id` the one at
    /// `off`? Numbers are not compared, which may have a suffix, nor what is not ASCII, which has more than one
    /// spelling.
    fn same(&self, id: u32, off: u32) -> bool {
        let Some(text) = self.text else { return true };
        let at = |o: u32, i: usize| text[o as usize + i];
        let of = |i: usize| {
            if id < s::NPRE {
                PRE[id as usize].as_bytes().get(i).copied().unwrap_or(0)
            } else {
                at(*self.names.row(id as usize), i)
            }
        };
        let part = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
        if at(off, 0).is_ascii_digit() {
            return true;
        }
        let mut i = 0;
        loop {
            let (a, b) = (of(i), at(off, i));
            if a > 127 || b > 127 {
                return true;
            }
            if a != b {
                return i > 0 && !part(a) && !part(b);
            }
            if i > 0 && !part(a) {
                return true;
            }
            i += 1;
        }
    }
    /// The symbol of a name, if it occurs.
    pub fn find(&self, n: &str) -> Option<u32> {
        if n.is_empty() {
            return None;
        }
        let key = Self::key(n);
        self.here(key).or_else(|| self.older(key))
    }
    /// Does the name occur in this crate? Without a library below, all names of `PRE` do.
    pub fn occurs(&self, n: &str) -> bool {
        self.here(Self::key(n)).is_some()
    }
    fn key(n: &str) -> u64 {
        // It reads some bytes behind the name.
        if n.len() > 24 {
            return key_of(&[n.as_bytes(), &[0; 16]].concat(), 0, n.len());
        }
        let mut b = [0u8; 40];
        b[..n.len()].copy_from_slice(n.as_bytes());
        key_of(&b, 0, n.len())
    }
    fn here(&self, key: u64) -> Option<u32> {
        // Where there is still room, there is none in the later levels.
        for level in &self.tabs {
            for s in level.near(key) {
                match s.key.load(Acquire) {
                    0 => return None,
                    k if k == key => return Some(s.number()),
                    _ => {}
                }
            }
        }
        None
    }
    #[cold]
    #[inline(never)]
    fn older(&self, key: u64) -> Option<u32> {
        self.old.iter().find_map(|o| crate::image::symbol(o, key))
    }
    #[cold]
    #[inline(never)]
    fn higher(&self, key: u64, off: u32) -> u32 {
        self.deep.store(true, Relaxed);
        self.tabs[1..]
            .iter()
            .find_map(|level| self.probe(*level, key, off))
            .unwrap_or_else(|| limits::is_full("too many names"))
    }
    /// The number that no symbol reaches.
    #[inline]
    fn end(&self) -> usize {
        self.most.min(limits::end(limits::Shared::Symbols))
    }
}

const K1: u64 = 0xa076_1d64_78bd_642f;

const K2: u64 = 0xe703_7ed1_a0b4_28db;

#[inline]
fn rd8(b: &[u8], p: usize) -> u64 {
    u64::from_le_bytes(*b[p..].first_chunk().expect("behind a text are zeros"))
}

/// What the table knows the text of `n` bytes at `p` by. Most names are short: then it is the text itself.
#[inline(always)]
pub fn key_of(b: &[u8], p: usize, n: usize) -> u64 {
    debug_assert!(n != 0, "an empty text has no key");
    if n <= 8 {
        rd8(b, p) & (u64::MAX >> (64 - 8 * n as u32))
    } else {
        long_key(b, p, n)
    }
}
fn long_key(b: &[u8], p: usize, n: usize) -> u64 {
    // The length goes into the last factor: next to the text it could make up for another letter.
    let mut h = K1;
    let mut q = p;
    while q + 8 < p + n {
        h = mix(h ^ rd8(b, q), K2);
        q += 8;
    }
    mix(h ^ rd8(b, p + n - 8), K1 ^ n as u64) | 1 << 63
}

pub fn raw_bit(sym: u32) -> u64 {
    1 << (sym & 63)
}
