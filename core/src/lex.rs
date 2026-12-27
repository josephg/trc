//! Lexer. A token is one u32: 6-bit kind + 26-bit payload. No positions are stored: diagnostics
//! re-lex. Open brackets carry the distance to their partner, so any `{...}` can be skipped in O(1).
use crate::memory::rows;
use crate::{glob::fail, shared::One, unicode, util::*};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

macro_rules! kinds {
    ($($n:ident)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[repr(u32)] enum K_ {$($n),*} pub mod k {
            use super::K_; $(pub const $n: u32 = K_::$n as u32;)*
        }
    }
}
kinds! { EOF IDENT KW INT INTBIG FLOAT CHAR BYTE STR BSTR LIFE
 LP LB LC RP RB RC
 COMMA SEMI COLON PATH DOT DOT2 DOT2EQ ARROW FATARROW HASH AT
 EQ // compound assignments: same order as the binary operators below
 MULEQ DIVEQ REMEQ ADDEQ SUBEQ SHLEQ SHREQ ANDEQ XOREQ OREQ
 STAR SLASH PCT PLUS MINUS SHL SHR AND XOR OR
 EQEQ NE LT GT LE GE ANDAND OROR BANG
 MACID /* identifier directly before a `!`: only macros have that */ ODD // see `odd`

 NTO NTC // invisible brackets around a macro fragment; `NTO` like the others, payload of `NTC`: its kind, see `mac::fr`
}
/// `ODD` tokens: legal only within macros. `TRAP` starts what `panic!` stands for: TRAP `(` message and arguments `)`.
pub mod odd {
    use super::{k, tok};
    pub const DOLLAR: u32 = tok(k::ODD, 0);
    pub const QUEST: u32 = tok(k::ODD, 1);
    pub const TILDE: u32 = tok(k::ODD, 2);
    pub const TRAP: u32 = tok(k::ODD, 3);
    /// What stands directly behind a string, byte or char literal: only macros and attributes may have that.
    pub const SUFFIX: u32 = tok(k::ODD, 4);
    /// A value that fits everywhere, in the place of a wrong part, see recover.rs.
    pub const ANYTHING: u32 = tok(k::ODD, 5);
    /// `<-` and `...`, which are two tokens in the text: what `G::glued` tells the macros. The parser has no use for
    /// them.
    pub const LEFT_ARROW: u32 = tok(k::ODD, (1 << 26) - 1);
    pub const DOT3: u32 = tok(k::ODD, (1 << 26) - 2);
    /// The first of `n` tokens that stand for a type or bound of which nothing is known, see lenient.rs.
    pub const fn wrong(n: u32) -> u32 {
        tok(k::ODD, 5 + n)
    }
    /// The number of such tokens from `t` on, or 0 if it is none.
    pub const fn wrongs(t: u32) -> u32 {
        if t & 63 == k::ODD && t > ANYTHING {
            (t >> 6) - 5
        } else {
            0
        }
    }
}

macro_rules! syms { ($cnt:ident: $($n:ident $s:literal)*) => { #[allow(non_camel_case_types,
    clippy::upper_case_acronyms)] #[repr(u32)] enum S_ {$($n),*, N_}
  pub mod s { use super::S_; $(pub const $n: u32 = S_::$n as u32;)* pub const $cnt: u32 = S_::N_ as u32; }
  pub static PRE: &[&str] = &[$($s),*]; } }
syms! { NPRE:
AS "as" ASYNC "async" AWAIT "await" BREAK "break" CONTINUE "continue" CRATE "crate" DYN "dyn"
ELSE "else" FALSE "false" FOR "for" IF "if"
IN "in" LET "let" LOOP "loop" MATCH "match" MOVE "move" MUT "mut" PUB "pub" REF "ref" RETURN "return"
SELFTY "Self" SELF "self"
SUPER "super" TRUE "true" UNSAFE "unsafe" WHERE "where" WHILE "while" ABSTRACT "abstract"
OVERRIDE "override" PRIV "priv" TRY "try"
TYPEOF "typeof" UNSIZED "unsized" VIRTUAL "virtual" YIELD "yield"
UNDERSCORE "_" BECOME "become" BOX "box" DO "do" FINAL "final"
// What items begin with; see `itemlike`. The last one is no keyword.
CONST "const" ENUM "enum" EXTERN "extern" FN "fn" IMPL "impl" MOD "mod" STATIC "static" STRUCT "struct"
TRAIT "trait" TYPE "type" USE "use" MACRO "macro"
UNION "union"
BOOL "bool" TCHAR "char" I128 "i128" I8 "i8" I16 "i16" I32 "i32" I64 "i64" ISIZE "isize" U8 "u8"
U16 "u16" U32 "u32" U64 "u64" USIZE "usize" U128 "u128" TSTR "str" F32 "f32" F64 "f64" F16 "f16" F128 "f128"
MAIN "main" LEN "len" WADD "wrapping_add" WSUB "wrapping_sub" WMUL "wrapping_mul" WNEG "wrapping_neg"
CORE "core" MEM "mem" SIZE_OF "size_of" MIN "MIN" MAX "MAX"
SIZED "Sized" FCLONE "clone" DERIVE "derive" DERIVE_CONST "derive_const" CLONE "Clone" COPY "Copy"
ALLOW "allow" WARN "warn" DENY "deny" EXPECT "expect" INLINE "inline"
COLD "cold" MUST_USE "must_use" REPR "repr" DOC "doc" BUILTIN "builtin"
FNONCE "FnOnce" FNMUT "FnMut" TFN "Fn" OUTPUT "Output" TDROP "Drop" FDROP "drop"
MACRO_RULES "macro_rules" MACRO_USE "macro_use" MACRO_EXPORT "macro_export"
// Kinds of macro fragments, in the order of `mac::fr`
FR_BLOCK "block" FR_EXPR "expr" FR_EXPR21 "expr_2021" FR_IDENT "ident" FR_ITEM "item"
FR_LIFETIME "lifetime" FR_LITERAL "literal" FR_META "meta"
FR_PAT "pat" FR_PATP "pat_param" FR_PATH "path" FR_STMT "stmt" FR_TT "tt" FR_TY "ty" FR_VIS "vis"
// Macros that are not `macro_rules!` underneath, in the order of `mac::Native`
STRINGIFY "stringify" CONCAT "concat" LINE "line" COLUMN "column" FILE "file" MODULE_PATH "module_path"
CFG "cfg" COMPILE_ERROR "compile_error" CFG_SELECT "cfg_select"
INCLUDE "include" INCLUDE_STR "include_str" INCLUDE_BYTES "include_bytes" ENV "env"
OPTION_ENV "option_env" CONCAT_BYTES "concat_bytes"
CFG_ATTR "cfg_attr" ALL "all" ANY "any" NOT "not" LANG "lang" AUTO "auto" STD "std" ALLOC "alloc"
POINTEE_SIZED "PointeeSized" META_SIZED "MetaSized" GEN "gen" COROUTINE "coroutine" ITEM "Item" }
/// `union`, which only the name after it makes the begin of an item.
pub const UNI: u32 = tok(k::IDENT, s::UNION);
/// `gen`, a keyword of 2024 that nothing else needs: see `G::gen_at`.
pub const GENI: u32 = tok(k::IDENT, s::GEN);
/// What items begin with, as bits.
pub const ITEMS: u64 = 1 << s::UNION
    | 1 << s::CONST
    | 1 << s::ENUM
    | 1 << s::EXTERN
    | 1 << s::FN
    | 1 << s::IMPL
    | 1 << s::MACRO
    | 1 << s::MOD
    | 1 << s::STATIC
    | 1 << s::STRUCT
    | 1 << s::TRAIT
    | 1 << s::TYPE
    | 1 << s::USE;
/// Is keyword `t`, or `union`, one of `words`, given as bits? The `$crate` of a macro is a keyword too, but with a
/// number above all these.
#[inline]
pub fn is_among(t: u32, words: u64) -> bool {
    t.payload() < 64 && words >> t.payload() & 1 != 0
}
/// Is `t` among the last 15 keywords, as all in `ITEMS` are, or `union`? For many tokens at once, so in one step:
/// identifiers and keywords differ in the lowest bit after the subtraction.
#[inline]
pub const fn itemlike(t: u32) -> bool {
    t.wrapping_sub(k::IDENT | (s::UNION - 15) << 6) & !(15 << 6 | 1) == 0
}
const _: () =
    assert!(ITEMS >> (s::UNION - 15) << (s::UNION - 15) == ITEMS && ITEMS >> s::UNION == 1 && k::KW == k::IDENT + 1);
pub const NKW: u32 = s::UNION; // `_` counts as a keyword
/// Not in `k`, as it is no token: the kind of the second word of each pair in front of an expansion, see `X::begin`.
pub const CONTEXT: u32 = 63;

#[inline]
pub const fn tok(kind: u32, payload: u32) -> u32 {
    kind | payload << 6
}
/// The two parts of a token. Written for the number that a token still is, until it has a type of its own: so all
/// places that take one apart can be found.
pub trait Token: Copy {
    /// One of `k`.
    fn kind(self) -> u32;
    /// The name of an identifier or a keyword, the distance from an open bracket to its partner, a number.
    fn payload(self) -> u32;
}
impl Token for u32 {
    #[inline(always)]
    fn kind(self) -> u32 {
        self & 63
    }
    #[inline(always)]
    fn payload(self) -> u32 {
        self >> 6
    }
}
#[inline]
pub const fn kw(sym: u32) -> u32 {
    tok(k::KW, sym)
}

/// Largest token position + 1, source and expansions together: `Def` has 28 bits for one. So far behind each token is
/// its `side` word, see `mac`.
pub const XMAX: usize = 1 << 30;
/// PROTOTYPE: only what signatures need has to fit in 28 bits. The expansions of the bodies of programs are behind it.
pub const SIGS: usize = 1 << 28;
pub const UNMATCHED: &str = "unmatched closing bracket";
/// Symbols that macros may add, see `Syms::fresh`.
const FRESH: usize = 1 << 25;
/// Lock-free symbol table in levels, each four times the size of the one before. A name lives within `WIN` slots of its
/// home, in the first level where these are not all taken by others. Slots are never freed, so all threads agree on
/// where that is, and nothing ever moves. Names of up to 8 bytes are their own key (exact); longer ones use a 63-bit
/// hash with the top bit set. Ids are dense but schedule-dependent: never order by them.
pub struct Syms {
    tabs: [Level; LEVELS],
    /// Every new name writes this, every name read needs the fields around it.
    next: One<Alone<AtomicU32>>,
    pub names: VArr<u32>,
    /// The keys of the names from `first` on, those that are new here; 0 for one that is in no table. An image has
    /// them, and to look for them in the table would touch all of it.
    keys: VArr<u64>,
    first: u32,
    /// How many names of images are in the table, as they occur here; and whether any name is in a level behind the
    /// first.
    again: AtomicU32,
    deep: std::sync::atomic::AtomicBool,
    /// The symbols of images. Asked only about names that are new here.
    old: Vec<crate::image::OldSyms>,
    /// `G::patsym`, and the names with `DROPS` that occur here.
    marks: Option<VArr<crate::told::Told<u8>>>,
    pub drops: std::sync::Mutex<Vec<u32>>,
    /// Was there a `MACID`?
    pub macs: std::sync::atomic::AtomicBool,
    // the names that are written `r#name` somewhere, here or below: a bit for each, `raw_bit`, which others may share
    pub raws: One<std::sync::atomic::AtomicU64>,
    // a `macro_rules` within brackets
    pub rules: std::sync::atomic::AtomicBool,
    // an `include!` within brackets
    pub includes: std::sync::atomic::AtomicBool,
    /// Where those are: addresses of the tokens. Some may be there twice, or not be there any more, as a chunk may be
    /// lexed again.
    pub spots: std::sync::Mutex<Vec<usize>>,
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
    /// For each 64 bytes of source what tells which token is where, see `lex1`.
    pub blocks: &'static [AtomicU32],
    /// With `-g`: the tokens of the program, and for each of those where it is in the source, or 0 if it is in that of
    /// an image. Else null.
    pub places: (usize, &'static [AtomicU32]),
}
#[repr(C, align(16))]
struct Slot {
    key: AtomicU64,
    id: AtomicU32, // id + 1
}
crate::zeroed! {
    Slot { key id }
}
/// As many homes as a power of two, and `WIN` slots more.
#[derive(Clone, Copy)]
struct Level(&'static [Slot]);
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
                    .expect("symbol table full");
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
        let t = Syms {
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
        if id as usize >= FRESH {
            return None;
        }
        self.names.set(id as usize, off);
        Some(id)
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
            .expect("symbol table full")
    }
}

const K1: u64 = 0xa076_1d64_78bd_642f;
const K2: u64 = 0xe703_7ed1_a0b4_28db;
#[inline]
fn rd8(b: &[u8], p: usize) -> u64 {
    u64::from_le_bytes(*b[p..].first_chunk().expect("behind a text are zeros"))
}
#[inline]
pub fn key_of(b: &[u8], p: usize, n: usize) -> u64 {
    debug_assert!(n != 0, "an empty text has no key");
    if n <= 8 {
        return rd8(b, p) & (u64::MAX >> (64 - 8 * n as u32));
    }
    // The length goes into the last factor: next to the text it could make up for another letter.
    let mut h = K1;
    let mut q = p;
    while q + 8 < p + n {
        h = mix(h ^ rd8(b, q), K2);
        q += 8;
    }
    mix(h ^ rd8(b, p + n - 8), K1 ^ n as u64) | 1 << 63
}

#[rustfmt::skip]
/// May names go on with it?
pub fn word(c: u8) -> bool { CLASS[c as usize] & 1 != 0 }
static CLASS: [u8; 256] = {
    // 1 ident-continue, 2 ident-start, 4 digit, 8 whitespace
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let c = i as u8;
        if c.is_ascii_alphabetic() || c == b'_' {
            t[i] = 3
        } else if c.is_ascii_digit() {
            t[i] = 5
        } else if c == b' ' || c >= 9 && c <= 13 {
            t[i] = 8
        }
        i += 1;
    }
    t
};

pub struct LexErr(pub usize, pub &'static str);

/// `}` and `{` tokens (local indices) whose partner is in another chunk.
#[derive(Default)]
pub struct Loose {
    /// Every doc comment is an attribute, whatever follows: the text that a proc macro parses.
    pub docs: bool,
    pub close: Vec<u32>,
    pub open: Vec<u32>,
    // `Syms::strict`, if the text is of another crate
    pub strict: Option<bool>,
}

/// Character-class bitmaps for one 64-byte block.
#[derive(Clone, Copy)]
struct Bits {
    id: u64,
    start: u64,
    nl: u64,
}
/// The 64 bytes from `p` on. Behind the text that is read there are at least 128 zeros.
#[inline(always)]
fn block(src: &[u8], p: usize) -> &[u8; 64] {
    src[p..].first_chunk().expect("behind a text are zeros")
}
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn classify(b: &[u8; 64]) -> (u64, u64, u64) {
    use std::arch::aarch64::*;
    // Nibble-table classification: bit set in LO[c & 15] & HI[c >> 4] when c is an identifier byte.
    // 1: digits 30-39, 2: 41-4F/61-6F, 4: 50-5A/70-7A, 8: 5F; and for whitespace 16: 09-0D, 32: 20
    const LO: [u8; 16] = [37, 7, 7, 7, 7, 7, 7, 7, 7, 23, 22, 18, 18, 18, 2, 10];
    const HI: [u8; 16] = [16, 0, 32, 1, 2, 12, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    // SAFETY: the instructions are there, by the `cfg` above; what they read is within `b` and the tables.
    unsafe {
        let v = vld1q_u8_x4(b.as_ptr());
        let (lo, hi, m) = (vld1q_u8(LO.as_ptr()), vld1q_u8(HI.as_ptr()), vdupq_n_u8(15));
        let bit = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
        let class = |x| vandq_u8(vqtbl1q_u8(lo, vandq_u8(x, m)), vqtbl1q_u8(hi, vshrq_n_u8::<4>(x)));
        let c = (class(v.0), class(v.1), class(v.2), class(v.3));
        let id = |x| vtstq_u8(x, m);
        let ws = |x| vcgtq_u8(x, m);
        let nl = |x| vceqq_u8(x, vdupq_n_u8(10));
        let mask = |a, b, c, d| {
            let s0 = vpaddq_u8(vandq_u8(a, bit), vandq_u8(b, bit));
            let s1 = vpaddq_u8(vandq_u8(c, bit), vandq_u8(d, bit));
            let s = vpaddq_u8(s0, s1);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(s, s)))
        };
        (
            mask(id(c.0), id(c.1), id(c.2), id(c.3)),
            mask(ws(c.0), ws(c.1), ws(c.2), ws(c.3)),
            mask(nl(v.0), nl(v.1), nl(v.2), nl(v.3)),
        )
    }
}
// x86-64 picks its version at compile time, so that it inlines: see .cargo/config.toml.
#[cfg(all(target_arch = "x86_64", target_feature = "avx512bw", target_feature = "avx512vbmi"))]
#[inline(always)]
fn classify(b: &[u8; 64]) -> (u64, u64, u64) {
    use std::arch::x86_64::*;
    // Bit 7 set for identifier bytes; VPERMI2B looks up all of ASCII at once.
    static ID: [u8; 128] = {
        let mut t = [0; 128];
        let mut i = 0;
        while i < 128 {
            t[i] = (CLASS[i] & 1) << 7 | CLASS[i] & 8;
            i += 1;
        }
        t
    };
    // SAFETY: the instructions are there, by the `cfg` above; what they read is within `b` and the tables.
    unsafe {
        let v = _mm512_loadu_si512(b.as_ptr().cast());
        let id = _mm512_permutex2var_epi8(
            _mm512_loadu_si512(ID.as_ptr().cast()),
            v,
            _mm512_loadu_si512(ID.as_ptr().add(64).cast()),
        );
        let (hi, ws) = (_mm512_movepi8_mask(v), _mm512_test_epi8_mask(id, _mm512_set1_epi8(8)));
        (_mm512_movepi8_mask(id) & !hi, ws & !hi, _mm512_cmpeq_epi8_mask(v, _mm512_set1_epi8(10)))
    }
}
#[cfg(all(
    target_arch = "x86_64",
    not(all(target_feature = "avx512bw", target_feature = "avx512vbmi"))
))]
#[inline(always)]
fn classify(b: &[u8; 64]) -> (u64, u64, u64) {
    use std::arch::x86_64::*;
    let mut r = (0, 0, 0);
    for i in 0..4 {
        // SAFETY: the instructions are there, by the `cfg` above; what they read is within `b` and the tables.
        unsafe {
            let v = _mm_loadu_si128(b[i * 16..].as_ptr().cast());
            let c = |x| _mm_set1_epi8(x);
            let within = |x, lo, n| {
                let d = _mm_sub_epi8(x, c(lo));
                _mm_cmpeq_epi8(_mm_min_epu8(d, c(n)), d)
            }; // lo..=lo+n
            let mask = |x| (_mm_movemask_epi8(x) as u64) << (i * 16);
            let id = _mm_or_si128(
                _mm_or_si128(within(_mm_or_si128(v, c(32)), b'a' as i8, 25), within(v, b'0' as i8, 9)),
                _mm_cmpeq_epi8(v, c(b'_' as i8)),
            );
            r = (
                r.0 | mask(id),
                r.1 | mask(_mm_or_si128(within(v, 9, 4), _mm_cmpeq_epi8(v, c(32)))),
                r.2 | mask(_mm_cmpeq_epi8(v, c(10))),
            );
        }
    }
    r
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn classify(b: &[u8; 64]) -> (u64, u64, u64) {
    let bits = |f: fn(u8) -> bool| (0..64).fold(0, |m, i| m | (f(b[i]) as u64) << i);
    (bits(|c| CLASS[c as usize] & 1 != 0), bits(|c| CLASS[c as usize] & 8 != 0), bits(|c| c == b'\n'))
}
/// Punctuation by first byte: token kind, and kind when followed by `=` / by the same byte.
#[rustfmt::skip]
static PUNCT: [[u8; 4]; 128] = { // without `!` and `#`: [single, with '=', doubled, special handling]
    let mut t = [[0u8; 4]; 128];
    macro_rules! p {
        ($c:literal, $a:ident) => { t[$c as usize] = [k::$a as u8, 0, 0, 0] };
        ($c:literal, $a:ident, $e:ident) => { t[$c as usize] = [k::$a as u8, k::$e as u8, 0, 0] };
        ($c:literal, $a:ident, $e:ident, $d:ident) => { t[$c as usize] = [k::$a as u8, k::$e as u8, k::$d as u8, 0] };
    }
    p!(b',', COMMA); p!(b';', SEMI); p!(b'@', AT);
    p!(b'=', EQ, EQEQ); p!(b'+', PLUS, ADDEQ); p!(b'*', STAR, MULEQ); p!(b'%', PCT, REMEQ); p!(b'^', XOR, XOREQ);
    p!(b'&', AND, ANDEQ, ANDAND);
    p!(b'|', OR, OREQ, OROR);
    p!(b'-', MINUS, SUBEQ);
    p!(b'<', LT, LE, SHL);
    p!(b'>', GT, GE, SHR);
    p!(b':', COLON); t[b':' as usize][2] = k::PATH as u8; p!(b'.', DOT); t[b'.' as usize][2] = k::DOT2 as u8;
    t };

/// Lexes `src[p..end]`; `src` must be followed by at least 128 NUL bytes. Tokens go to `out`.
/// `pos` optionally receives byte offsets (diagnostics only). Returns the token count (without EOF).
///
/// Works on bitmaps: one bit per token start (identifier runs, and every punctuation byte), so
/// whitespace costs nothing and identifier lengths come from a count-trailing-zeros.
pub fn lex(
    src: &[u8],
    begin: usize,
    end: usize,
    out: &mut [u32],
    syms: &Syms,
    pos: Option<&mut Vec<u32>>,
    loose: Option<&mut Loose>,
) -> Result<usize, LexErr> {
    let nth = (out.as_ptr() as usize).wrapping_sub(syms.places.0) / 4;
    let r = if pos.is_some() {
        lex1::<true, false>(src, begin, end, out, syms, pos, &[], loose)
    } else if nth < syms.places.1.len() {
        lex1::<false, true>(src, begin, end, out, syms, None, &syms.places.1[nth..], loose)
    } else {
        lex1::<false, false>(src, begin, end, out, syms, None, &[], loose)
    };
    if syms.e15 {
        if let Ok(n) = r {
            unkey(&mut out[..n], syms);
        }
    }
    r
}
/// Where the token is that comes `n` after the one at `p`, if there is nothing but names, punctuation, and simple
/// numbers and strings in between: what `lex` says, only sooner. `line`: the number of the line and where it begins.
pub fn nth(src: &[u8], p: usize, mut n: u32, line: &mut (u32, usize)) -> Option<usize> {
    let at = |i: usize| src[i]; // behind the last token are 128 NUL bytes, and those end it
                                // It may be the second half of a `<-` or `...` itself, and what follows does not begin
                                // with that.
    if n != 0 && p != 0 && matches!(&src[p - 1..p + 2], [b'<', b'-', b'>' | b'='] | b"...") {
        return None;
    }
    let (mut base, mut prev, mut skip) = (p, 0, 0);
    loop {
        let (id, ws, nl) = classify(block(src, base));
        let mut start = !ws & !(id & (id << 1 | prev)) & !0 << skip;
        prev = id >> 63;
        skip = 0;
        let mut next = base + 64;
        // A line that begins in here before bit `to`.
        let mut lines = |to: u32| {
            let m = nl & ((1u64 << (to & 63)).wrapping_sub(1) | (to > 63) as u64 * !0);
            if m != 0 {
                *line = (line.0 + m.count_ones(), base + 64 - m.leading_zeros() as usize);
            }
        };
        while start != 0 {
            let off = start.trailing_zeros() as usize;
            let p = base + off;
            let (c, d) = (at(p), at(p + 1));
            // A comment that is no documentation ends with the line.
            if c == b'/' && c == d {
                if matches!(at(p + 2), b'/' | b'!') {
                    return None;
                }
                let m = nl >> off;
                if m != 0 {
                    start &= !0 << (off as u32 + m.trailing_zeros());
                    continue;
                }
                (next, prev) = (base + 64, 0);
                while at(next) != b'\n' {
                    if at(next) == 0 {
                        return None;
                    }
                    next += 1;
                }
                break;
            }
            if n == 0 {
                if c == b'/' && d == b'*' || c > 127 || c == 0 {
                    return None;
                }
                lines(off as u32);
                return Some(p);
            }
            n -= 1;
            start &= start - 1;
            if id >> off & 1 != 0 {
                let mut e = p + (!(id >> off)).trailing_zeros() as usize;
                if e >= base + 64 {
                    e = base + 64;
                    while CLASS[at(e) as usize] & 1 != 0 {
                        e += 1;
                    }
                }
                if matches!(at(e), b'"' | b'\'' | b'#' | 128..) || c <= b'9' && matches!(at(e), b'.' | b'+' | b'-') {
                    return None;
                }
                continue;
            }
            let t = if c < 128 { PUNCT[c as usize] } else { return None };
            // `lex` has read `<-` and `...` whole when it comes to what is behind them.
            if matches!(&src[p..p + 4], [b'<', b'-', b'>' | b'=', _] | b"....") {
                return None;
            }
            let e = p + if t[0] == 0 {
                match c {
                    b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'#' | b'$' | b'?' | b'~' => 1,
                    b'!' | b'/' if d != b'*' && (c, d) != (b'/', b'/') || c == b'!' => 1 + (d == b'=') as usize,
                    // Most strings are short and simple.
                    b'"' => {
                        let mut e = p + 1;
                        while at(e) != b'"' {
                            e += (at(e) == b'\\') as usize;
                            if matches!(at(e), b'\n' | 0) {
                                return None;
                            }
                            e += 1;
                        }
                        e += 1;
                        if CLASS[at(e) as usize] & 1 != 0 || at(e) > 127 {
                            return None;
                        }
                        e - p
                    }
                    _ => return None,
                }
            } else if d == b'=' && t[1] != 0 {
                2
            } else if d == c && t[2] != 0 {
                2 + (at(p + 2) == b'=' && matches!(c, b'<' | b'>' | b'.')) as usize
            } else if d == b'>' && (c == b'-' || c == b'=') {
                2
            } else {
                1
            };
            if e == p + 1 {
                continue;
            }
            if e - base < 64 {
                start &= !0 << (e - base);
            } else {
                (next, prev) = (e, 0);
                break;
            }
        }
        lines(64);
        base = next;
    }
}
/// Where the last line up to `p` begins, but not before `s`; and how many end in the at most 128 bytes from `from` on
/// to `p`.
pub fn line_at(src: &[u8], s: usize, from: usize, p: usize) -> (usize, u32) {
    let nl = |i: usize| classify(block(src, i)).2;
    let up_to = |i: usize, n: usize| {
        let m = nl(i);
        if n > 63 {
            m
        } else {
            m & ((1 << n) - 1)
        }
    };
    let n = up_to(from, p - from).count_ones()
        + if p - from > 64 {
            up_to(from + 64, p - from - 64).count_ones()
        } else {
            0
        };
    let mut e = p;
    while e >= s + 64 {
        let m = nl(e - 64);
        if m != 0 {
            return (e - m.leading_zeros() as usize, n);
        }
        e -= 64;
    }
    (src[s..e].iter().rposition(|c| *c == b'\n').map_or(s, |a| s + a + 1), n)
}
/// Which of the 64 bytes from `p` on end a line.
#[inline]
pub fn newlines(src: &[u8], p: usize) -> u64 {
    debug_assert!(p + 64 <= src.len());
    classify(block(src, p)).2
}
/// How many lines end before each 128 bytes of `src[s..e]`, and in all of it.
pub fn ends(src: &[u8], s: usize, e: usize) -> Vec<u32> {
    let mut o = Vec::with_capacity((e - s) / 128 + 2);
    let nl = |i: usize| classify(block(src, i)).2;
    let (mut n, mut p) = (0, s);
    while p + 128 <= e {
        o.push(n);
        n += nl(p).count_ones() + nl(p + 64).count_ones();
        p += 128;
    }
    if p < e {
        o.push(n);
        n += src[p..e].iter().filter(|c| **c == b'\n').count() as u32;
    }
    o.push(n);
    o
}
/// See `Syms::e15`.
fn unkey(l: &mut [u32], syms: &Syms) {
    for i in 0..l.len() {
        if l[i].kind() != k::KW || !matches!(l[i].payload(), s::ASYNC | s::AWAIT | s::TRY | s::DYN) {
            continue;
        }
        // `dyn` is one only before a bound.
        if l[i] == kw(s::DYN) {
            if let Some(&n) = l.get(i + 1) {
                if matches!(n.kind(), k::IDENT | k::LIFE)
                    || n == odd::DOLLAR
                    || n == odd::QUEST
                    || matches!(n, x if x == kw(s::FOR) || x == kw(s::CRATE) || x == kw(s::SELF) || x == kw(s::SUPER)
                        || x == kw(s::CONST))
                    || n.kind() == k::LP
                        && i > 0
                        && (matches!(l[i - 1].kind(), k::AND | k::LT | k::LIFE | k::ARROW)
                            || l[i - 1] == kw(s::MUT)
                            || l[i - 1] == kw(s::FOR))
                {
                    continue;
                }
            }
        }
        let mac = l.get(i + 1) == Some(&k::BANG);
        if mac {
            syms.macs.store(true, Relaxed);
        }
        l[i] = tok(if mac { k::MACID } else { k::IDENT }, l[i].payload());
    }
}
/// The `name!` of a macro that is called.
#[derive(Clone, Copy)]
struct Called {
    /// How many brackets were open there.
    depth: usize,
    /// The number of the token `!`.
    bang: u32,
}
impl Called {
    /// Are its brackets among those that are `open`, given by their tokens? They are right behind the `!`, or behind
    /// one name as in `macro_rules! name {`.
    fn is_open(self, open: &[u32]) -> bool {
        // What is open at this depth was opened behind the `!`, by this call or by something later.
        open.get(self.depth).is_some_and(|bracket| bracket - self.bang < 3)
    }
}
/// `POS`: `pos` is there; `AT`: `places` is, where the place of each token is to go.
fn lex1<const POS: bool, const AT: bool>(
    src: &[u8],
    begin: usize,
    end: usize,
    out: &mut [u32],
    syms: &Syms,
    mut pos: Option<&mut Vec<u32>>,
    places: &[AtomicU32],
    mut loose: Option<&mut Loose>,
) -> Result<usize, LexErr> {
    let mut n = 0usize;
    let strict = loose.as_ref().and_then(|l| l.strict).unwrap_or(syms.strict);
    let mut open: Vec<u32> = Vec::with_capacity(64);
    macro_rules! at {
        ($i:expr) => {
            src[$i]
        };
    }
    macro_rules! push {
        ($t:expr, $s:expr) => {{
            let t = $t;
            out[n] = t;
            if POS {
                if let Some(v) = &mut pos {
                    v.push($s as u32)
                }
            }
            if AT {
                places[n].store($s as u32, Relaxed);
            }
            n += 1;
        }};
    }
    macro_rules! pop {
        () => {{
            n -= 1;
            if POS {
                if let Some(v) = &mut pos {
                    v.pop();
                }
            }
        }};
    }
    // Behind a literal that ended at `$e`: a suffix?
    macro_rules! suffix {
        ($e:expr) => {
            {
                let p = $e;
                if CLASS[at!(p) as usize] & 2 != 0 || at!(p) > 127 {
                    let e = suffix(src, p)?; if e > p { push!(odd::SUFFIX, p); } e
                } else {
                    p
                }
            }
        };
    }
    // The name right before a quote or `#`, if it is not the suffix of another literal.
    macro_rules! before {
        ($st:expr) => {
            if n > 0 && out[n - 1] == odd::SUFFIX {
                None
            } else {
                prefix(src, begin, $st, n > 2 && out[n - 3] == odd::SUFFIX && out[n - 2] == k::HASH)
            }
        };
    }
    // the outermost `name!` that something open belongs to
    let mut mac: Option<Called> = None;
    let mut about = (NONE, 0); // the number of tokens before the last doc comment, and where that is
                               // A `;` alone is nothing that a comment can be about. Looked at late, as there are many
                               // of them.
    macro_rules! stale {
        () => {
            if about.0 < n {
                let next = out[about.0];
                if next == k::SEMI {
                    return Err(LexErr(about.1, NOTHING));
                }
                if next == kw(s::ELSE) {
                    return Err(LexErr(behind_doc(src, about.1), "expected expression, found keyword `else`"));
                }
            }
        };
    }
    macro_rules! doc { ($s:expr, $e:expr) => {{
        let (l, e) = (open.len(), $e);
        let docs = loose.as_ref().is_some_and(|l| l.docs);
        let inside = docs || mac.is_some_and(|mac| mac.is_open(&open)); // never if `about.0 == n`
        // Mostly: behind another one, or before an item, a field or a statement. A CR in it: see `load::text`.
        let usual = at!($s + 2) != b'!'
            && (about.0 == n || !inside && (l == 0 || out[open[l - 1] as usize] == k::LC)
                && (n == 0 || DOC_AFTER >> (out[n - 1] & 63) & 1 != 0))
                    && !(POS && src[$s..e].contains(&b'\r'));
        let m =
            if usual { NONE } else { doc(src, begin, ($s, $s + 3, e), out, n,
                if !inside { None } else { Some(if docs { usize::MAX / 2 } else if POS { 128 } else { 0 }) }, &open,
                    syms)? };
                        if m == NONE { stale!(); about = (n, $s); } else {
                            if POS { if let Some(v) = &mut pos { v.extend((0..m).map(|_| $s as u32)); } }
                                if AT { for i in n..n + m { places[i].store($s as u32, Relaxed); } } n += m; } }}; }
    let mut base = begin;
    let mut b;
    // Notes for `G::offset` how many tokens are before the block at `base`, but for the first one, and above that where
    // in it the next can start. Blocks within comments and literals have 0. Two stretches of source never have the same
    // word.
    let marks = if POS { &[][..] } else { syms.blocks };
    macro_rules! mark {
        ($from:expr) => {
            mark!($from, 0)
        };
        ($from:expr, $more:expr) => {
            if !marks.is_empty() && base != begin && base < end {
                marks[base >> 6].store((n + $more) as u32 | (($from).max(base) - base << 26) as u32, Relaxed);
            }
        };
    }
    // Loads the block at `base`; `$from` is the first position that still counts, before which so many tokens end that
    // are not there yet.
    macro_rules! block {
        ($from:expr) => {
            block!($from, 0)
        };
        ($from:expr, $more:expr) => {{
            let (id, ws, nl) = classify(block(src, base));
            let prev = base > begin && CLASS[at!(base - 1) as usize] & 1 != 0;
            b = Bits { id, start: !ws & !(id & (id << 1 | prev as u64)), nl };
            mark!($from, $more);
            if $from > base {
                b.start &= !0 << ($from - base);
            }
            if end < base + 64 {
                b.start &= if end > base { !(!0 << (end - base)) } else { 0 };
            }
        }};
    }
    // Continues after a token that ended at `$e`, which may lie blocks ahead.
    macro_rules! seek {
        ($e:expr) => {
            seek!($e, 0)
        };
        ($e:expr, $more:expr) => {{
            let e = $e;
            if e - base < 64 {
                b.start &= !0 << (e - base);
            } else {
                base += (e - base) & !63;
                block!(e, $more);
            }
        }};
    }
    block!(begin);
    let mut tail = begin;
    loop {
        while b.start == 0 {
            base += 64;
            if base >= end {
                break;
            }
            block!(base);
        }
        if b.start == 0 {
            break;
        }
        let off = b.start.trailing_zeros() as usize;
        let st = base + off;
        let c = at!(st);
        if b.id >> off & 1 != 0 {
            // Identifier, keyword or number: the run ends at the next clear bit.
            b.start &= b.start - 1;
            let mut len = (!(b.id >> off)).trailing_zeros() as usize;
            if off + len >= 64 {
                let mut e = st + len;
                while CLASS[at!(e) as usize] & 1 != 0 {
                    e += 1;
                }
                len = e - st;
                seek!(e, 1);
            }
            let e = st + len;
            tail = e;
            if c > b'9' {
                if c == b'b' && len == 1 && (at!(e) == b'"' || at!(e) == b'\'') {
                    let f = if at!(e) == b'"' {
                        let f = skip_str(src, st, e, end)?;
                        push!(tok(k::BSTR, syms.intern(key_of(src, st, f - st) | 1 << 63, st as u32)), st);
                        suffix!(f)
                    } else {
                        let (v, f) = quoted(src, st, e)?;
                        push!(tok(k::BYTE, v), st);
                        suffix!(f)
                    };
                    tail = f;
                    seek!(f);
                    continue;
                }
                let key = if len <= 8 {
                    rd8(src, st) & (!0u64 >> (64 - 8 * len as u32))
                } else {
                    key_of(src, st, len)
                };
                let id = syms.intern(key, st as u32);
                push!(id << 6 | (k::IDENT + (id < NKW) as u32), st);
            } else {
                // In a macro, `$x.0.$f()` is of the fields `0` and `$f`: the `0.` is no number.
                let mut v = 0u64;
                let mut p = st;
                while at!(p).is_ascii_digit() {
                    v = v.wrapping_mul(10).wrapping_add((at!(p) - b'0') as u64);
                    p += 1;
                }
                if p == e
                    && len < 8
                    && (c != b'0' || len == 1)
                    && !(at!(e) == b'.'
                        && fraction(src, e)
                        && !(at!(e + 1) == b'$' && st > 1 && at!(st - 1) == b'.' && at!(st - 2) != b'.'))
                {
                    push!(tok(k::INT, v as u32), st);
                    continue;
                }
                let (f, kind) = number(src, st)?;
                push!(tok(kind, syms.intern(key_of(src, st, f - st), st as u32)), st);
                // `e` can be within the number.
                if off + len >= 64 && !marks.is_empty() {
                    marks[base >> 6].store(0, Relaxed);
                }
                if f != e {
                    tail = f;
                    seek!(f);
                }
                if off + len >= 64 {
                    mark!(f);
                }
            }
            continue;
        }
        b.start &= b.start - 1;
        let d = at!(st + 1);
        tail = st + 1;
        macro_rules! two {
            ($k:expr) => {{
                push!($k as u32, st);
                tail = st + 2;
                if off < 63 {
                    b.start &= b.start - 1;
                } else {
                    seek!(st + 2);
                }
            }};
        }
        macro_rules! close {
            ($k:ident, $o:ident) => {{
                let Some(o) = open.pop() else {
                    return Err(LexErr(st, UNMATCHED));
                };
                let ot = &mut out[o as usize];
                if *ot != k::$o {
                    open.push(o);
                    let kinds = open.iter().map(|o| out[*o as usize] & 63).collect();
                    return Err(wrong_bracket(src, st, end, kinds));
                }
                if about.0 == n {
                    return Err(LexErr(about.1, NOTHING));
                }
                *ot = tok(k::$o, n as u32 - o);
                push!(tok(k::$k, 0), st);
            }};
        }
        match c {
            b'(' => {
                open.push(n as u32);
                push!(k::LP, st)
            }
            b')' => close!(RP, LP),
            b'{' => {
                open.push(n as u32);
                push!(k::LC, st)
            }
            b'}' if open.is_empty() && loose.is_some() => {
                if about.0 == n {
                    return Err(LexErr(about.1, NOTHING));
                }
                if let Some(l) = &mut loose {
                    l.close.push(n as u32);
                }
                push!(k::RC, st)
            }
            b'}' => close!(RC, LC),
            b'[' => {
                open.push(n as u32);
                push!(k::LB, st)
            }
            b']' => close!(RB, LB),
            b'/' if d == b'/' => {
                let what = at!(st + 2);
                let is_doc = what == b'/' && at!(st + 3) != b'/' || what == b'!';
                // Line comment: jump to the next newline bit.
                let m = b.nl & !0 << off;
                if m != 0 {
                    let q = m.trailing_zeros();
                    tail = base + q as usize;
                    b.start &= !0 << q;
                } else {
                    loop {
                        base += 64;
                        if base >= end {
                            tail = end;
                            b.start = 0;
                            break;
                        }
                        let (_, _, nl) = classify(block(src, base));
                        if nl != 0 {
                            tail = base + nl.trailing_zeros() as usize;
                            block!(tail);
                            break;
                        }
                    }
                }
                if is_doc {
                    doc!(st, tail - (at!(tail) == b'\n' && at!(tail - 1) == b'\r') as usize);
                    mark!(tail);
                }
            }
            b'/' if d == b'*' => {
                let (mut depth, mut p) = (1, st + 2);
                while depth > 0 {
                    if p >= end {
                        return Err(LexErr(st, "unterminated block comment"));
                    }
                    if at!(p) == b'*' && at!(p + 1) == b'/' {
                        depth -= 1;
                        p += 2;
                    } else if at!(p) == b'/' && at!(p + 1) == b'*' {
                        depth += 1;
                        p += 2;
                    } else {
                        p += 1;
                    }
                }
                if at!(st + 2) == b'!' || at!(st + 2) == b'*' && !matches!(at!(st + 3), b'*' | b'/') {
                    doc!(st, p - 2);
                }
                tail = p;
                seek!(p);
            }
            b'/' => {
                if d == b'=' {
                    two!(k::DIVEQ)
                } else {
                    push!(k::SLASH, st)
                }
            }
            b'"' => {
                let (mut s, mut p) = (st, 0);
                if st > begin && CLASS[at!(st - 1) as usize] & 1 != 0 {
                    if let Some(q) = before!(st) {
                        let lit = match &src[q..st] {
                            b"c" => strict,
                            w @ (b"r" | b"br" | b"cr") if w[0] != b'c' || strict => {
                                p = skip_raw(src, q, st, end)?;
                                true
                            }
                            _ => false,
                        };
                        if lit {
                            pop!();
                            s = q;
                        } else if strict {
                            return Err(LexErr(q, PREFIX));
                        }
                    }
                }
                if p == 0 {
                    p = skip_str(src, s, st, end)?;
                }
                push!(
                    tok(
                        if s == st || at!(s) == b'r' { k::STR } else { k::BSTR },
                        syms.intern(key_of(src, s, p - s) | 1 << 63, s as u32)
                    ),
                    s
                );
                p = suffix!(p);
                tail = p;
                seek!(p);
            }
            b'\'' => {
                let mut p = st + 1;
                if st > begin && CLASS[at!(st - 1) as usize] & 1 != 0 {
                    if let Some(q) = before!(st).filter(|_| strict) {
                        return Err(LexErr(q, PREFIX));
                    }
                }
                if CLASS[d as usize] & 2 != 0 && at!(st + 2) != b'\'' {
                    while CLASS[at!(p) as usize] & 1 != 0 {
                        p += 1;
                    }
                    let mut sym = 0;
                    if matches!(at!(p), b'\'' | b'#' | 128..) && !(at!(p) == b'#' && !strict) {
                        if at!(p) == b'#' && p == st + 2 && d == b'r' && named(src, p + 1) {
                            (sym, p) = raw_name(src, p + 1, syms)?;
                            if sym < NKW && sym != s::STATIC || syms.e24 && sym == s::GEN {
                                sym = syms.intern(key_of(src, st + 1, p - st - 1), st as u32 + 1);
                            }
                            if at!(p) == b'\'' {
                                return Err(LexErr(st, ONE));
                            }
                        }
                        // `'r#loop` is another than `'loop`, which nothing may be called
                        else if at!(p) == b'#' {
                            return Err(LexErr(st, PREFIX));
                        } else if at!(p) == b'\'' {
                            return Err(LexErr(st, ONE));
                        }
                        // Else the name goes on, see `wide`.
                    } else {
                        sym = syms.intern(key_of(src, st + 1, p - st - 1), st as u32 + 1);
                    }
                    push!(tok(k::LIFE, sym), st);
                } else if d > 127 && named(src, p) && at!(p + unicode::first(&src[p..]).map_or(0, |c| c.1)) != b'\'' {
                    let (sym, e) = wide_name(src, p, syms);
                    if at!(e) == b'\'' || at!(e) == b'#' && strict {
                        return Err(LexErr(st, if at!(e) == b'#' { PREFIX } else { ONE }));
                    }
                    p = e;
                    push!(tok(k::LIFE, sym), st);
                } else {
                    let (v, e) = quoted(src, st, st)?;
                    push!(tok(k::CHAR, v), st);
                    p = suffix!(e);
                }
                tail = p;
                seek!(p);
            }
            _ => {
                if c >= 128 {
                    let (kind, sym, s, e) = wide(src, begin, st, syms, strict)?;
                    if kind != k::EOF {
                        if s < st {
                            pop!();
                        }
                        push!(tok(kind, sym), if kind == k::LIFE { s - 1 } else { s });
                    }
                    tail = e;
                    seek!(e);
                    continue;
                }
                let t = PUNCT[c as usize];
                if t[0] == 0 {
                    if c == b'#' && st > begin && CLASS[at!(st - 1) as usize] & 1 != 0 {
                        if let Some(q) = before!(st) {
                            let w = &src[q..st];
                            let e = if w == b"r" && named(src, st + 1) {
                                let (sym, e) = raw_name(src, st + 1, syms)?;
                                pop!();
                                push!(tok(k::IDENT, sym), q);
                                e
                            } else if matches!(w, b"r" | b"br") || w == b"cr" && strict {
                                let e = skip_raw(src, q, st, end)?;
                                pop!();
                                push!(
                                    tok(
                                        if w == b"r" { k::STR } else { k::BSTR },
                                        syms.intern(key_of(src, q, e - q) | 1 << 63, q as u32)
                                    ),
                                    q
                                );
                                suffix!(e)
                            } else if w == b"k" && strict && named(src, st + 1) {
                                let (t, e) = forced(src, st + 1, syms)?;
                                pop!();
                                if t.kind() == k::HASH {
                                    push!(tok(k::IDENT, s::BUILTIN), q);
                                    push!(k::HASH, q);
                                    push!(tok(k::IDENT, t.payload()), q);
                                } else {
                                    push!(t, q);
                                }
                                e
                            } else if strict {
                                return Err(LexErr(q, PREFIX));
                            } else {
                                push!(k::HASH, st);
                                st + 1
                            };
                            tail = e;
                            seek!(e);
                            continue;
                        }
                    }
                    if c == b'!' {
                        if d == b'=' {
                            two!(k::NE)
                        } else {
                            if n > 0 && out[n - 1] & 63 == k::IDENT && !mac.is_some_and(|mac| mac.is_open(&open)) {
                                mac = Some(Called { depth: open.len(), bang: n as u32 });
                            }
                            bang(out, n, syms, loose.is_some() || !open.is_empty());
                            push!(k::BANG, st)
                        }
                    } else if c == b'#' {
                        if about.0 == n && d == b'!' {
                            return Err(LexErr(
                                st,
                                "an inner attribute is not permitted following an outer doc comment",
                            ));
                        }
                        push!(k::HASH, st)
                    } else {
                        push!(odd_tok(c, st)?, st)
                    }
                    continue;
                }
                if d == b'=' && t[1] != 0 {
                    two!(t[1])
                } else if d == c && t[2] != 0 {
                    let e = at!(st + 2);
                    if e == b'=' && (c == b'<' || c == b'>' || c == b'.') {
                        push!(
                            match c {
                                b'<' => k::SHLEQ,
                                b'>' => k::SHREQ,
                                _ => k::DOT2EQ,
                            },
                            st
                        );
                        tail = st + 3;
                        seek!(st + 3);
                    } else if e == b'.' && c == b'.' {
                        // `...`, see `G::glued`: what comes behind it does not begin with its last `.`.
                        push!(k::DOT2, st);
                        push!(k::DOT, st + 2);
                        tail = st + 3;
                        seek!(st + 3);
                    } else {
                        two!(t[2])
                    }
                } else if d == b'>' && (c == b'-' || c == b'=') {
                    two!(if c == b'-' { k::ARROW } else { k::FATARROW })
                } else if c == b'<' && d == b'-' {
                    // `<-`, the same: in `<->` there is no `->`.
                    push!(k::LT, st);
                    push!(k::MINUS, st + 1);
                    tail = st + 2;
                    seek!(st + 2);
                } else {
                    push!(t[0] as u32, st)
                }
            }
        }
    }
    if about.0 == n {
        return Err(LexErr(about.1, NOTHING));
    }
    stale!();
    if tail > end {
        return Err(LexErr(end, "token straddles chunk"));
    }
    if let Some(l) = loose {
        l.open = open;
    } else if let Some(&o) = open.last() {
        let at = pos.map_or(end, |v| v[o as usize] as usize);
        return Err(LexErr(at, "unclosed bracket"));
    }
    out[n] = k::EOF;
    if AT {
        places[n].store(end as u32, Relaxed);
    }
    Ok(n)
}

/// Notes that the last token is directly before a `!`.
#[cold]
#[inline(never)]
fn bang(out: &mut [u32], n: usize, syms: &Syms, inside: bool) {
    if n == 0 {
        return;
    }
    let t = &mut out[n - 1];
    if *t & 63 != k::IDENT {
        return;
    }
    *t += k::MACID - k::IDENT;
    if inside && *t >> 6 == s::MACRO_RULES {
        syms.rules.store(true, Relaxed);
        syms.spots.lock().unwrap().push(t as *mut u32 as usize);
    }
    if inside && *t >> 6 == s::INCLUDE {
        syms.includes.store(true, Relaxed);
    }
    if !syms.macs.load(Relaxed) {
        syms.macs.store(true, Relaxed);
    }
}
/// The token for a character that only macros use.
#[cold]
#[inline(never)]
fn odd_tok(c: u8, st: usize) -> Result<u32, LexErr> {
    Ok(match c {
        b'$' => odd::DOLLAR,
        b'?' => odd::QUEST,
        b'~' => odd::TILDE,
        _ => return Err(LexErr(st, "unexpected character")),
    })
}
/// The start of the identifier right before the character at `q`, unless it is a raw one, a number or the name of a
/// lifetime. `lit`: a suffix of a literal and `#` come before it, as in `"a"r#x`.
#[cold]
fn prefix(src: &[u8], begin: usize, q: usize, lit: bool) -> Option<usize> {
    let n = src[begin..q].iter().rev().take_while(|c| CLASS[**c as usize] & 1 != 0).count();
    let raw = |at: usize| {
        at > begin + 1
            && src[at - 2..].starts_with(b"r#")
            && (at < begin + 3 || CLASS[src[at - 3] as usize] & 1 == 0 && !(lit && matches!(src[at - 3], b'"' | b'\'')))
    };
    // Of a name with others than ASCII letters this may be the end only.
    let all = q - src[begin..q]
        .iter()
        .rev()
        .take_while(|c| **c > 127 || CLASS[**c as usize] & 1 != 0)
        .count();
    let life = |at: usize| at > begin && src[at - 1] == b'\'';
    let no = |at: usize| raw(at) || life(at);
    (n != 0 && src[q - n] > b'9' && !(no(q - n) || all < q - n && no(all) && all + unicode::more(&src[all..]) == q))
        .then_some(q - n)
}
const PREFIX: &str = "unknown literal prefix";
pub const SUFFIX: &str = "suffixes on string, byte and char literals are invalid";
const NOEND: &str = "unterminated string";
const CR: &str = "bare CR not allowed in this literal";
const NONASCII: &str = "non-ASCII character in byte literal";
const ONE: &str = "character literal may only contain one codepoint";
/// Can a name start here?
fn named(src: &[u8], p: usize) -> bool {
    let c = src[p];
    if c < 128 {
        CLASS[c as usize] & 2 != 0
    } else {
        unicode::first(&src[p..]).is_some_and(|c| unicode::starts(c.0))
    }
}
/// The end of the suffix at `p` of a literal, if there is one.
#[cold]
fn suffix(src: &[u8], p: usize) -> Result<usize, LexErr> {
    let e = if named(src, p) { p + unicode::more(&src[p..]) } else { p };
    if e == p + 1 && src[p] == b'_' {
        return Err(LexErr(p, "underscore literal suffix is not allowed"));
    }
    Ok(e)
}
#[derive(Clone, Copy, PartialEq)]
enum Lit {
    Str,
    Byte,
    C,
}
/// Kind and the place of the first `#` or `"` of the string literal at `st`, and if it is raw.
fn lit_kind(t: &[u8], mut p: usize) -> (Lit, usize, bool) {
    let k = match t[p] {
        b'b' => Lit::Byte,
        b'c' => Lit::C,
        _ => Lit::Str,
    };
    p += (k != Lit::Str) as usize;
    let raw = t[p] == b'r';
    (k, p + raw as usize, raw)
}
/// End of the string literal at `st` whose quote is at `open`; everything in it is valid.
#[inline]
fn skip_str(src: &[u8], st: usize, open: usize, end: usize) -> Result<usize, LexErr> {
    let (mut p, mut odd) = (open + 1, st != open);
    loop {
        match src[p] {
            b'"' => break,
            b'\\' => {
                odd = true;
                p += 2
            }
            b'\r' => {
                odd = true;
                p += 1
            }
            0 if p >= end => return Err(LexErr(st, NOEND)),
            _ => p += 1,
        }
    }
    if odd {
        unescape(src, open + 1, p, lit_kind(src, st).0, &mut |_, _| ())?;
    }
    Ok(p + 1)
}
/// End of the raw string literal at `st`, whose first `#` or `"` is at `p`.
#[cold]
fn skip_raw(src: &[u8], st: usize, mut p: usize, end: usize) -> Result<usize, LexErr> {
    let h = src[p..].iter().take_while(|c| **c == b'#').count();
    p += h;
    if src[p] != b'"' {
        return Err(LexErr(p, "found invalid character; only `#` is allowed in raw string delimitation"));
    }
    if h > 255 {
        return Err(LexErr(st, "too many `#` symbols: raw strings may be delimited by up to 255 `#` symbols"));
    }
    let s = p + 1;
    loop {
        p += 1;
        if p >= end {
            return Err(LexErr(st, "unterminated raw string"));
        }
        if src[p] == b'"' && src[p + 1..].iter().take(h).take_while(|c| **c == b'#').count() == h {
            break;
        }
    }
    plain(src, s, p, lit_kind(src, st).0)?;
    Ok(p + 1 + h)
}
/// Checks what stands for itself in a literal.
fn plain(src: &[u8], s: usize, e: usize, kind: Lit) -> Result<(), LexErr> {
    for p in s..e {
        match src[p] {
            b'\r' if src[p + 1] != b'\n' => return Err(LexErr(p, CR)),
            0 if kind == Lit::C => return Err(LexErr(p, "null characters in C string literals are not supported")),
            128.. if kind == Lit::Byte => return Err(LexErr(p, NONASCII)),
            _ => {}
        }
    }
    Ok(())
}
/// The escape at `p`: its value, if that is a byte and not a character, and what follows it.
fn escape(src: &[u8], p: usize, kind: Lit) -> Result<(u32, bool, usize), LexErr> {
    let hex = |q: usize, m| (src[q] as char).to_digit(16).ok_or(LexErr(q, m));
    Ok(match src[p + 1] {
        b'n' => (10, false, p + 2),
        b'r' => (13, false, p + 2),
        b't' => (9, false, p + 2),
        b'\\' => (92, false, p + 2),
        b'\'' => (39, false, p + 2),
        b'"' => (34, false, p + 2),
        b'0' if kind != Lit::C => (0, false, p + 2),
        b'x' => {
            const M: &str = "invalid character in numeric character escape, or it is too short";
            let v = hex(p + 2, M)? * 16 + hex(p + 3, M)?;
            if kind == Lit::Str && v > 127 {
                return Err(LexErr(p, "out of range hex escape"));
            }
            if kind == Lit::C && v == 0 {
                return Err(LexErr(p, "null characters in C string literals are not supported"));
            }
            (v, kind != Lit::Str, p + 4)
        }
        b'0' => return Err(LexErr(p, "null characters in C string literals are not supported")),
        b'u' if kind == Lit::Byte => return Err(LexErr(p, "unicode escape in byte string")),
        b'u' => {
            const M: &str = "incorrect unicode escape sequence";
            if src[p + 2] != b'{' || src[p + 3] == b'_' {
                return Err(LexErr(p, M));
            }
            let (mut v, mut q, mut n) = (0, p + 3, 0);
            while src[q] != b'}' {
                if src[q] != b'_' {
                    let d = hex(q, M)?;
                    n += 1;
                    if n > 6 {
                        return Err(LexErr(p, "overlong unicode escape"));
                    }
                    v = v << 4 | d;
                }
                q += 1;
            }
            if n == 0 {
                return Err(LexErr(p, "empty unicode escape"));
            }
            if char::from_u32(v).is_none() {
                return Err(LexErr(p, "invalid unicode character escape"));
            }
            if v == 0 && kind == Lit::C {
                return Err(LexErr(p, "null characters in C string literals are not supported"));
            }
            (v, false, q + 1)
        }
        _ => return Err(LexErr(p, "unknown character escape")),
    })
}
/// Gives `f` what is between the quotes of a string literal piece by piece: a character, or a byte.
fn unescape(src: &[u8], mut p: usize, e: usize, kind: Lit, f: &mut dyn FnMut(u32, bool)) -> Result<(), LexErr> {
    while p < e {
        let c = src[p];
        if c != b'\\' {
            if c == b'\r' && src[p + 1] == b'\n' {
                p += 1;
                continue;
            }
            if matches!(c, b'\r' | 0 | 128..) {
                plain(src, p, p + 1, kind)?;
            }
            f(c as u32, true);
            p += 1;
            continue;
        }
        // A `\` at the end of a line: the string goes on at the next character that is not white space.
        if src[p + 1] == b'\n' || src[p + 1] == b'\r' && src[p + 2] == b'\n' {
            p += 1;
            while matches!(src[p], b' ' | b'\n' | b'\t' | b'\r') {
                p += 1;
            }
            continue;
        }
        let (v, byte, q) = escape(src, p, kind)?;
        f(v, byte);
        p = q;
    }
    Ok(())
}
/// Value and end of the char or byte literal at `st` whose quote is at `q`.
fn quoted(src: &[u8], st: usize, q: usize) -> Result<(u32, usize), LexErr> {
    let (byte, p) = (q != st, q + 1);
    let (v, e) = match src[p] {
        b'\'' => return Err(LexErr(st, "empty character literal")),
        b'\n' | b'\r' | b'\t' => return Err(LexErr(p, "character constant must be escaped")),
        b'\\' => {
            let (v, _, e) = escape(src, p, if byte { Lit::Byte } else { Lit::Str })?;
            (v, e)
        }
        c if c < 128 => (c as u32, p + 1),
        _ => {
            let Some((c, n)) = unicode::first(&src[p..]) else {
                return Err(LexErr(p, "invalid UTF-8"));
            };
            if byte {
                return Err(LexErr(p, NONASCII));
            }
            (c as u32, p + n)
        }
    };
    if src[e] != b'\'' {
        return Err(LexErr(
            st,
            if src[e..].iter().take_while(|c| **c != b'\n' && **c != 0).any(|c| *c == b'\'') {
                ONE
            } else {
                "unterminated character literal"
            },
        ));
    }
    Ok((v, e + 1))
}
/// The symbol and the end of the name at `p`, which has characters that are not ASCII (or none, then it is that of a
/// raw identifier).
#[cold]
fn wide_name(src: &[u8], p: usize, syms: &Syms) -> (u32, usize) {
    let e = p + unicode::more(&src[p..]);
    if !src[p..e].is_ascii() {
        if let Some(n) = unicode::nfc(std::str::from_utf8(&src[p..e]).unwrap()) {
            // Names are where the source is, but this one is not in there.
            let (room, text) = syms.room.zip(syms.text).expect("set by `text_at`");
            let at = room.0.fetch_add(n.len() + 16, Relaxed);
            if at + n.len() + 128 > text.len() {
                fail(0, "too many names that are not in NFC");
            }
            text.put(at, n.as_bytes());
            return (syms.intern(key_of(format!("{n}\0\0\0\0\0\0\0\0").as_bytes(), 0, n.len()), at as u32), e);
        }
    }
    (syms.intern(key_of(src, p, e - p), p as u32), e)
}
/// What a character that is not ASCII can be: white space, or part of a name (of a lifetime, if there is an `'`). The
/// kind of the token (`EOF`: none), its symbol, start and end.
#[cold]
fn wide(src: &[u8], begin: usize, st: usize, syms: &Syms, strict: bool) -> Result<(u32, u32, usize, usize), LexErr> {
    let Some((c, n)) = unicode::first(&src[st..]) else {
        return Err(LexErr(st, "the file is not valid UTF-8"));
    };
    if matches!(c, '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}') {
        return Ok((k::EOF, 0, st, st + n));
    }
    let mut s = st;
    while s > begin && CLASS[src[s - 1] as usize] & 1 != 0 {
        s -= 1;
    }
    if s == st && !unicode::starts(c) || !unicode::continues(c) {
        return Err(LexErr(st, "unknown start of token"));
    }
    if s < st && src[s] <= b'9' {
        return Err(LexErr(st, "invalid suffix for number literal"));
    }
    let (sym, e) = wide_name(src, s, syms);
    let life = s < st && s > begin && src[s - 1] == b'\'';
    if strict && (src[e] == b'#' || !life && matches!(src[e], b'"' | b'\'')) {
        return Err(LexErr(s, PREFIX));
    }
    if life && src[e] == b'\'' {
        return Err(LexErr(s, ONE));
    }
    Ok((if life { k::LIFE } else { k::IDENT }, sym, s, e))
}
/// The token for `k#name`, whose name is at `p`. One that is no keyword is a word that nothing begins with; the real
/// core has such in macros. Contextual keywords stay identifiers. `HASH` with a name: syntax that macros of the library
/// use, `builtin # name` for the rest of the compiler.
#[cold]
fn forced(src: &[u8], p: usize, syms: &Syms) -> Result<(u32, usize), LexErr> {
    if [&b"offset_of("[..], b"type_ascribe(", b"field_of(", b"wrap_binder(", b"unwrap_binder(", b"deref("]
        .iter()
        .any(|w| src[p..].starts_with(w))
    {
        let (sym, e) = wide_name(src, p, syms);
        return Ok((tok(k::HASH, sym), e));
    }
    if !src.windows(15).any(|w| w == b"forced_keywords") {
        return Err(LexErr(p - 2, "forced keywords are experimental"));
    }
    let (sym, e) = wide_name(src, p, syms);
    let weak = matches!(&src[p..e], b"auto" | b"default" | b"macro_rules" | b"raw" | b"safe" | b"union");
    Ok((
        if sym < NKW {
            kw(sym)
        } else if weak {
            tok(k::IDENT, sym)
        } else {
            kw(s::ABSTRACT)
        },
        e,
    ))
}
pub fn raw_bit(sym: u32) -> u64 {
    1 << (sym & 63)
}
/// The raw identifier whose name is at `p`.
#[cold]
fn raw_name(src: &[u8], p: usize, syms: &Syms) -> Result<(u32, usize), LexErr> {
    let (sym, e) = wide_name(src, p, syms);
    syms.raws.fetch_or(raw_bit(sym), Relaxed);
    if matches!(sym, s::CRATE | s::SELF | s::SUPER | s::SELFTY | s::UNDERSCORE) {
        return Err(LexErr(p, "this cannot be a raw identifier"));
    }
    Ok((sym, e))
}
/// The documentation comment at `st`, whose text is `s..e`: checks that it is where one may be. Within the arguments or
/// the rules of a macro (`inside`) it is an attribute; the tokens for that (6 or 7) go to `out[n..]`. Returns how many,
/// or `NONE` if something must follow that it is about.
#[cold]
#[inline(never)]
fn doc(
    src: &[u8],
    begin: usize,
    (st, s, e): (usize, usize, usize),
    out: &mut [u32],
    n: usize,
    inside: Option<usize>,
    open: &[u32],
    syms: &Syms,
) -> Result<usize, LexErr> {
    for p in s..e {
        if src[p] == b'\r' && src[p + 1] != b'\n' {
            return Err(LexErr(p, "bare CR not allowed in doc-comment"));
        }
    }
    let inner = src[st + 2] == b'!';
    if let Some(room) = inside {
        // There is room for a token per byte, and `room` more.
        if n + 8 > st - begin + room {
            return Err(LexErr(st, "unsupported: this many documentation comments without text"));
        }
        let mut m = n;
        let mut push = |t: u32| {
            out[m] = t;
            m += 1;
        };
        push(k::HASH);
        if inner {
            push(k::BANG);
        }
        push(tok(k::LB, 4));
        push(tok(k::IDENT, s::DOC));
        push(k::EQ);
        push(tok(k::STR, syms.intern(key_of(src, st, e - st) | 1 << 63, st as u32)));
        push(k::RB);
        return Ok(m - n);
    }
    let t = |i: usize| if i < n { out[i] } else { 0 };
    let prev = if n > 0 { t(n - 1).kind() } else { k::EOF };
    // Is the `{` at `o` that of a type with fields or variants?
    let adt = |o: usize| {
        let mut q = o;
        while q > 0 && !matches!(t(q - 1).kind(), k::SEMI | k::LC | k::RC) {
            q -= 1;
            let x = t(q);
            if x == kw(s::STRUCT) || x == kw(s::ENUM) || x == tok(k::IDENT, s::UNION) && t(q + 1).kind() == k::IDENT {
                return true;
            }
        }
        false
    };
    let o = open.last().map(|o| *o as usize);
    if inner {
        // At the start, also after other inner attributes.
        let fresh = begin < 2 || src[begin - 1] != b'\n' || src[begin - 2] != b'}';
        let attr = prev == k::RB && {
            let mut q = n - 1;
            while q > 0 && !(t(q).kind() == k::LB && q + t(q).payload() as usize == n - 1) {
                q -= 1;
            }
            q > 1 && t(q - 1) == k::BANG && t(q - 2) == k::HASH
        };
        if !(prev == k::EOF && fresh || attr || prev == k::LC && !adt(n - 1)) {
            return Err(LexErr(st, "expected outer doc comment"));
        }
        return Ok(0);
    }
    let ok = match o.map(|o| t(o)) {
        None | Some(k::LC) => DOC_AFTER >> prev & 1 != 0,
        // Fields of a tuple struct or variant, arguments, elements of an array or, but for the first, of a tuple.
        _ => {
            let o = o.unwrap();
            let (after, list) =
                (o > 0 && matches!(t(o - 1).kind(), k::IDENT | k::RP | k::RB | k::GT), t(o).kind() == k::LP);
            let param = {
                let (mut q, mut d) = (o, 0);
                loop {
                    if q == 0 {
                        break false;
                    }
                    q -= 1;
                    match t(q).kind() {
                        k::RP | k::RB | k::RC if d > 0 || t(q).kind() != k::RC => d += 1,
                        k::LP | k::LB | k::LC if d > 0 => d -= 1,
                        k::LP | k::LB | k::LC | k::RC => break false,
                        _ if d == 0 && t(q) == k::SEMI => break false,
                        _ if d == 0 && t(q) == kw(s::FN) => break true,
                        _ => {}
                    }
                }
            };
            !param && (matches!(prev, k::COMMA | k::RB) || n - 1 == o && after == list)
        }
    };
    // `macro NAME { .. }` or `macro NAME(..) { .. }`: there it may be behind anything, `$(..)?` for one. Docs say
    // nothing there, so it goes.
    let rules = |o: u32| {
        let mut q = o as usize;
        if q > 0 && t(q - 1).kind() == k::RP {
            q -= 1;
            while q > 0 && !(t(q).kind() == k::LP && q + t(q).payload() as usize == o as usize - 1) {
                q -= 1;
            }
        }
        q > 1 && t(q - 1).kind() == k::IDENT && t(q - 2) == kw(s::MACRO)
    };
    if !ok && open.iter().any(|o| rules(*o)) {
        return Ok(0);
    }
    if !ok {
        return Err(LexErr(st, "found a documentation comment that doesn't document anything"));
    }
    Ok(NONE)
}
/// The tokens that a documentation comment may follow within braces.
const DOC_AFTER: u64 = 1 << k::EOF | 1 << k::LC | 1 << k::RC | 1 << k::SEMI | 1 << k::COMMA | 1 << k::RB | 1 << k::LT;
const NONE: usize = usize::MAX;
const NOTHING: &str = "found a documentation comment that doesn't document anything";
/// Where the token behind the documentation comment at `at` begins, if no other comment is between them.
#[cold]
fn behind_doc(src: &[u8], at: usize) -> usize {
    let end = at + lit_end(&src[at..]);
    end + src[end..].iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(0)
}
/// The text of the string literal at the start of `t`, or of a documentation comment.
pub fn lit_end(t: &[u8]) -> usize {
    if t[0] == b'/' {
        if t[1] == b'/' {
            let e = t.iter().position(|c| matches!(c, b'\n' | 0)).unwrap();
            return e - (t[e - 1] == b'\r') as usize;
        }
        let (mut d, mut p) = (0, 0);
        loop {
            if t[p..].starts_with(b"/*") {
                d += 1;
                p += 2;
            } else if t[p..].starts_with(b"*/") {
                d -= 1;
                p += 2;
                if d == 0 {
                    return p;
                }
            } else {
                p += 1;
            }
        }
    }
    let (_, q, raw) = lit_kind(t, 0);
    if raw {
        return skip_raw(t, 0, q, t.len()).unwrap_or(q);
    }
    let mut e = q + 1;
    while t[e] != b'"' {
        e += 1 + (t[e] == b'\\') as usize;
    }
    e + 1
}
/// How the string literal at the start of `t` is written; the text of a documentation comment as a raw one.
pub fn lit_text(t: &[u8]) -> String {
    if t[0] == b'/' {
        let s = String::from_utf8_lossy(&str_bytes(t, 0)).into_owned();
        let (mut n, mut most) = (0, 0);
        for c in s.bytes() {
            n = if c == b'"' {
                1
            } else if c == b'#' && n > 0 {
                n + 1
            } else {
                0
            };
            most = most.max(n);
        }
        let h = "#".repeat(most);
        format!("r{h}\"{s}\"{h}")
    } else {
        String::from_utf8_lossy(&t[..lit_end(t)]).into()
    }
}
/// Is it a C string?
pub fn is_cstr(t: &[u8]) -> bool {
    t[0] == b'c'
}
/// The value of the byte string whose text begins at `t`, behind its quote, if it has no other escapes than those of
/// `G::new_bytes`. Included files are long: no branches for what is common.
fn hexed(t: &[u8]) -> Option<Vec<u8>> {
    const DIGIT: [u8; 256] = {
        let (mut l, mut i, hex) = ([0; 256], 0, b"0123456789abcdef");
        while i < 16 {
            l[hex[i] as usize] = i as u8;
            l[hex[i].to_ascii_uppercase() as usize] = i as u8;
            i += 1;
        }
        l
    };
    let mut v = Vec::new();
    let mut p = 0;
    loop {
        // A part at a time, as nothing tells the length.
        let mut part = [0; 4096];
        for i in 0..part.len() {
            let w: &[u8; 4] = t[p..].first_chunk()?;
            let x = w[0] == b'\\' && w[1] == b'x';
            if !x && matches!(w[0], b'\\' | b'"' | b'\r') {
                match w[..2] {
                    [b'"', _] => {
                        v.extend_from_slice(&part[..i]);
                        return Some(v);
                    }
                    [b'\\', b'r'] => part[i] = b'\r',
                    [b'\\', c @ (b'"' | b'\\')] => part[i] = c,
                    _ => return None,
                }
                p += 2;
                continue;
            }
            part[i] = std::hint::select_unpredictable(x, DIGIT[w[2] as usize] << 4 | DIGIT[w[3] as usize], w[0]);
            p += std::hint::select_unpredictable(x, 4, 1);
        }
        v.extend_from_slice(&part);
    }
}
/// The value of the string literal at `off`; the lexer has checked it.
pub fn str_bytes(src: &[u8], off: usize) -> Vec<u8> {
    let t = &src[off..];
    let (kind, q, raw) = if t[0] == b'/' {
        (Lit::Str, 0, false)
    } else {
        lit_kind(t, 0)
    };
    if kind == Lit::Byte && !raw {
        if let Some(v) = hexed(&t[q + 1..]) {
            return v;
        }
    }
    let e = lit_end(t);
    let mut v = vec![];
    if t[0] == b'/' || raw {
        let (s, e) = if raw {
            let h = t[q..].iter().take_while(|c| **c == b'#').count();
            (q + h + 1, e - h - 1)
        } else if t[1] == b'/' {
            (3, e)
        } else {
            (3, e - 2)
        };
        for p in s..e {
            if !(t[p] == b'\r' && t[p + 1] == b'\n') {
                v.push(t[p]);
            }
        }
        return v;
    }
    // Mostly as it is written.
    let own = &t[q + 1..e - 1];
    if kind != Lit::C && !own.iter().fold(false, |a, c| a | matches!(c, b'\\' | b'\r')) {
        return own.to_vec();
    }
    let r = unescape(t, q + 1, e - 1, kind, &mut |c, byte| {
        if byte {
            v.push(c as u8)
        } else {
            v.extend(char::from_u32(c).unwrap().encode_utf8(&mut [0; 4]).as_bytes())
        }
    });
    if let Err(e) = r {
        fail(0, e.1);
    }
    v
}
/// Does the `.` at `p`, behind a number, belong to it? Not in `1..2` and `1.max(2)`.
#[inline]
fn fraction(src: &[u8], p: usize) -> bool {
    let c = src[p + 1];
    c != b'.' && CLASS[c as usize] & 2 == 0 && (c < 128 || !named(src, p + 1))
}
/// End and kind of the number at `st`.
#[inline(never)]
fn number(src: &[u8], st: usize) -> Result<(usize, u32), LexErr> {
    let run = |mut p: usize, m: u8| {
        while CLASS[src[p] as usize] & m != 0 || src[p] == b'_' {
            p += 1;
        }
        p
    };
    let dot = |p: usize| src[p] == b'.' && fraction(src, p);
    if src[st] == b'0' && matches!(src[st + 1], b'x' | b'o' | b'b') {
        let (e, hex) = (run(st, 1), src[st + 1] == b'x');
        digits(src, st, e)?;
        let bare = src[st + 2..e]
            .iter()
            .all(|c| *c == b'_' || if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() });
        return if bare && dot(e) {
            Err(LexErr(st, "only decimal float literals are supported"))
        } else {
            Ok((e, k::INTBIG))
        };
    }
    let mut p = run(st, 4);
    let mut kind = k::INTBIG;
    if dot(p) {
        kind = k::FLOAT;
        p += 1;
        if CLASS[src[p] as usize] & 4 == 0 {
            return Ok((p, kind));
        }
        p = run(p, 4);
    }
    if src[p] | 32 == b'e' {
        kind = k::FLOAT;
        let q = p + 1 + matches!(src[p + 1], b'+' | b'-') as usize;
        p = run(q, 4);
        if !src[q..p].iter().any(|c| *c != b'_') {
            return Err(LexErr(st, "expected at least one digit in exponent"));
        }
    }
    let e = run(p, 1);
    Ok((
        e,
        if e == p + 3 && matches!(&src[p..e], b"f32" | b"f64" | b"f16") || &src[p..e] == b"f128" {
            k::FLOAT
        } else {
            kind
        },
    ))
}
/// Checks the digits of the number with a radix at `st`.
fn digits(src: &[u8], st: usize, e: usize) -> Result<(), LexErr> {
    let radix = match src[st + 1] {
        b'x' => 16,
        b'o' => 8,
        _ => 2,
    };
    let mut any = false;
    for p in st + 2..e {
        let c = src[p] as char;
        if c == '_' {
            continue;
        }
        if c.to_digit(radix).is_some() {
            any = true;
        } else if c.is_ascii_digit() {
            return Err(LexErr(p, "invalid digit for this base"));
        } else if radix < 16 && c.eq_ignore_ascii_case(&'e') {
            return Err(LexErr(st, "only decimal float literals are supported"));
        } else {
            break;
        }
    }
    if any {
        Ok(())
    } else {
        Err(LexErr(st, "no valid digits found for number"))
    }
}
/// Length of the number that `l` begins with.
pub fn num_end(l: &[u8]) -> usize {
    number(l, 0).map_or(1, |x| x.0)
}
/// The digits of the FLOAT literal at `off` as `f64::from_str` takes them, and its suffix symbol.
pub fn float_lit(src: &[u8], off: usize) -> Option<(String, u32)> {
    let e = number(src, off).ok()?.0;
    let t: String = src[off..e].iter().filter(|c| **c != b'_').map(|c| *c as char).collect();
    let n = t
        .bytes()
        .position(|c| !(c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')))
        .unwrap_or(t.len());
    let suf = match &t[n..] {
        "" => 0,
        "f32" => s::F32,
        "f64" => s::F64,
        "f16" => s::F16,
        "f128" => s::F128,
        _ => return None,
    };
    Some((t[..n].into(), suf))
}
/// Value and suffix symbol of an INTBIG literal at `off`.
pub fn int_lit(src: &[u8], off: usize) -> Option<(u128, u32)> {
    let mut e = off;
    while CLASS[src[e] as usize] & 1 != 0 {
        e += 1;
    }
    let t = &src[off..e];
    let (radix, body) = match t {
        [b'0', b'x', r @ ..] => (16, r),
        [b'0', b'o', r @ ..] => (8, r),
        [b'0', b'b', r @ ..] => (2, r),
        _ => (10, t),
    };
    let cut = body
        .iter()
        .position(|&c| c != b'_' && (c as char).to_digit(radix).is_none())
        .unwrap_or(body.len());
    let mut v = 0u128;
    let mut any = false;
    for &c in &body[..cut] {
        if c != b'_' {
            any = true;
            v = v
                .checked_mul(radix as u128)?
                .checked_add((c as char).to_digit(radix)? as u128)?;
        }
    }
    if !any {
        return None;
    }
    let suf = &body[cut..];
    if suf.is_empty() {
        return Some((v, 0));
    }
    (s::I128..=s::U128).find(|&i| PRE[i as usize].as_bytes() == suf).map(|i| (v, i))
}

#[test]
fn classify_matches_the_class_table() {
    for c in 0..=255u8 {
        for at in 0..64 {
            for fill in [b' ', b'a', 0, 255] {
                let mut b = [fill; 64];
                b[at] = c;
                let bits = |f: fn(u8) -> bool| (0..64).fold(0u64, |m, i| m | (f(b[i]) as u64) << i);
                assert_eq!(
                    classify(&b),
                    (bits(|x| CLASS[x as usize] & 1 != 0), bits(|x| CLASS[x as usize] & 8 != 0), bits(|x| x == b'\n')),
                    "byte {c} at {at}"
                );
            }
        }
    }
}

/// `nth` counts signs by rules of its own: if it finds a token, it is where `lex` says.
#[test]
fn nth_finds_what_lex_does() {
    let signs = b"<>=-.&|:+*!, ";
    let syms = Syms::new(1 << 12, 0);
    for i in 0..signs.len().pow(4) {
        let mut text = b"a".to_vec();
        text.extend((0..4).map(|k| signs[i / signs.len().pow(k) % signs.len()]));
        text.extend(b"b c");
        let end = text.len();
        text.resize(end + 256, 0);
        let (mut tokens, mut places) = (vec![0; 64], vec![]);
        let count = match lex(&text, 0, end, &mut tokens, &syms, Some(&mut places), None) {
            Ok(count) => count,
            Err(e) => panic!("`{}`: {}", String::from_utf8_lossy(&text[..end]), e.1),
        };
        assert!(count >= 3);
        for from in 0..count {
            for to in from..count {
                let found = nth(&text, places[from] as usize, (to - from) as u32, &mut (1, 0));
                assert!(
                    found.is_none_or(|at| at == places[to] as usize),
                    "from token {from} to {to} of `{}`: {found:?}, not {}",
                    String::from_utf8_lossy(&text[..end]),
                    places[to]
                );
            }
        }
    }
}

/// The bracket at `st` does not close the last one of `open`. Which one is named is decided as rustc does: one that
/// closes another bracket further out is left for that, any other is passed over; if one is left over at the end, the
/// mistake is told there.
#[cold]
fn wrong_bracket(src: &[u8], st: usize, end: usize, mut open: Vec<u32>) -> LexErr {
    let mut p = st;
    while p < end {
        let closes = match src[p] {
            b')' => k::LP,
            b'}' => k::LC,
            b']' => k::LB,
            _ => 0,
        };
        match src[p] {
            b'(' => open.push(k::LP),
            b'{' => open.push(k::LC),
            b'[' => open.push(k::LB),
            b'/' if src[p + 1] == b'/' => {
                while p + 1 < end && src[p + 1] != b'\n' {
                    p += 1;
                }
            }
            b'"' => match skip_str(src, p, p, end) {
                Ok(q) => p = q - 1,
                Err(_) => break,
            },
            b'\'' if src[p + 1] == b'\\' => p += 3,
            b'\'' if src[p + 2] == b'\'' => p += 2,
            _ if closes != 0 => loop {
                match open.pop() {
                    None => return LexErr(p, "unexpected closing delimiter"),
                    Some(o) if o != closes && open.contains(&closes) => {}
                    _ => break,
                }
            },
            _ => {}
        }
        p += 1;
    }
    LexErr(st, "mismatched closing bracket")
}
