//! Copy of core/src/lex.rs with (1) the literals that real crates use: floats, raw, C strings, r#names; (2) a symbol table of levels,
//! which grows while several threads add to it and can stand on that of a blob. The rest is unchanged.
//!
//! Lexer. A token is one u32: 6-bit kind + 26-bit payload. No positions are stored: diagnostics
//! re-lex. Open brackets carry the distance to their partner, so any `{...}` can be skipped in O(1).
use crate::util::*;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};

macro_rules! kinds { ($($n:ident)*) => { #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[repr(u32)] enum K_ {$($n),*} pub mod k { use super::K_; $(pub const $n: u32 = K_::$n as u32;)* } } }
kinds! { EOF IDENT KW INT INTBIG CHAR BYTE STR BSTR LIFE
  LP LB LC RP RB RC
  COMMA SEMI COLON PATH DOT DOT2 DOT2EQ ARROW FATARROW HASH AT
  EQ // compound assignments: same order as the binary operators below
  MULEQ DIVEQ REMEQ ADDEQ SUBEQ SHLEQ SHREQ ANDEQ XOREQ OREQ
  STAR SLASH PCT PLUS MINUS SHL SHR AND XOR OR
  EQEQ NE LT GT LE GE ANDAND OROR BANG
  GAP /* end of a lexer chunk; payload = distance to the next chunk's first token */
  MACID /* identifier directly before a `!`: only macros have that */ ODD /* see `odd` */
  NTO NTC FLOAT CSTR /* invisible brackets around a macro fragment; `NTO` like the others, payload of `NTC`: its kind, see `mac::fr` */ }
/// `ODD` tokens: legal only within macros. `TRAP` starts what `panic!` stands for: TRAP `(` message and arguments `)`.
pub mod odd { use super::{k, tok}; pub const DOLLAR: u32 = tok(k::ODD, 0); pub const QUEST: u32 = tok(k::ODD, 1); pub const TILDE: u32 = tok(k::ODD, 2); pub const TRAP: u32 = tok(k::ODD, 3); }

macro_rules! syms { ($cnt:ident: $($n:ident $s:literal)*) => { #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[repr(u32)] enum S_ {$($n),*, N_}
  pub mod s { use super::S_; $(pub const $n: u32 = S_::$n as u32;)* pub const $cnt: u32 = S_::N_ as u32; }
  pub static PRE: &[&str] = &[$($s),*]; } }
syms! { NPRE:
  AS "as" ASYNC "async" AWAIT "await" BREAK "break" CONST "const" CONTINUE "continue" CRATE "crate" DYN "dyn" ELSE "else"
  ENUM "enum" EXTERN "extern" FALSE "false" FN "fn" FOR "for" IF "if" IMPL "impl" IN "in" LET "let" LOOP "loop"
  MATCH "match" MOD "mod" MOVE "move" MUT "mut" PUB "pub" REF "ref" RETURN "return" SELFTY "Self" SELF "self"
  STATIC "static" STRUCT "struct" SUPER "super" TRAIT "trait" TRUE "true" TYPE "type" UNSAFE "unsafe" USE "use"
  WHERE "where" WHILE "while" ABSTRACT "abstract" BECOME "become" BOX "box" DO "do" FINAL "final" MACRO "macro"
  OVERRIDE "override" PRIV "priv" TRY "try" TYPEOF "typeof" UNSIZED "unsized" VIRTUAL "virtual" YIELD "yield"
  UNDERSCORE "_"
  BOOL "bool" TCHAR "char" I8 "i8" I16 "i16" I32 "i32" I64 "i64" ISIZE "isize" U8 "u8" U16 "u16" U32 "u32" U64 "u64" USIZE "usize" TSTR "str"
  MAIN "main" LEN "len" AS_BYTES "as_bytes" WADD "wrapping_add" WSUB "wrapping_sub" WMUL "wrapping_mul" WNEG "wrapping_neg"
  IS_NULL "is_null" PADD "add" CORE "core" MEM "mem" SIZE_OF "size_of" MIN "MIN" MAX "MAX"
  SIZED "Sized" FCLONE "clone" DERIVE "derive" CLONE "Clone" COPY "Copy" ALLOW "allow" WARN "warn" DENY "deny" EXPECT "expect" INLINE "inline"
  READ "read" WRITE "write" COLD "cold" MUST_USE "must_use" REPR "repr" DOC "doc"
  FNONCE "FnOnce" FNMUT "FnMut" TFN "Fn" OUTPUT "Output" TDROP "Drop" FDROP "drop"
  MACRO_RULES "macro_rules" MACRO_USE "macro_use" MACRO_EXPORT "macro_export"
  // Kinds of macro fragments, in the order of `mac::fr`
  FR_BLOCK "block" FR_EXPR "expr" FR_EXPR21 "expr_2021" FR_IDENT "ident" FR_ITEM "item" FR_LIFETIME "lifetime" FR_LITERAL "literal" FR_META "meta"
  FR_PAT "pat" FR_PATP "pat_param" FR_PATH "path" FR_STMT "stmt" FR_TT "tt" FR_TY "ty" FR_VIS "vis"
  // Macros that are not `macro_rules!` underneath, in the order of `mac::Native`
  STRINGIFY "stringify" CONCAT "concat" LINE "line" COLUMN "column" FILE "file" MODULE_PATH "module_path" CFG "cfg" COMPILE_ERROR "compile_error" }
pub const NKW: u32 = s::BOOL; // `_` counts as a keyword

#[inline]
pub const fn tok(kind: u32, payload: u32) -> u32 {
    kind | payload << 6
}
#[inline]
pub const fn kw(sym: u32) -> u32 {
    tok(k::KW, sym)
}

/// Largest token position + 1, source and expansions together: `Def` has 28 bits for one. So far behind each token is its `side` word, see `mac`.
pub const XMAX: usize = 1 << 28;
pub const UNMATCHED: &str = "unmatched closing bracket";
/// Symbols that macros may add, see `Syms::fresh`.
const FRESH: usize = 1 << 25;
/// Lock-free symbol table in levels, each four times the size of the one before. A name lives within `WIN` slots of its home in the first level
/// where these are not all taken by others. Slots are never freed, so every thread agrees on where that is, and nothing ever moves.
/// Names of up to 8 bytes are their own key (exact); longer ones use a 63-bit hash with the top bit set. Ids are dense but
/// schedule-dependent: never order by them. Below `base` they are those of a blob, whose table is read-only and asked only about names that
/// are new here.
pub struct Syms { tabs: [(*mut Slot, u64); 5], next: Alone<AtomicU32>, pub base: u32, old: Option<(&'static [u64], &'static [u32])>, pub names: VArr<u32>, pub macs: std::sync::atomic::AtomicBool }
#[repr(C, align(16))]
struct Slot { key: AtomicU64, id: AtomicU32 /* id + 1 */ }
unsafe impl Sync for Syms {}
unsafe impl Send for Syms {}
const WIN: u64 = 16;
#[inline]
pub fn home(key: u64) -> u64 { key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20 }
impl Syms {
    /// `cap`: slots in the first level. `old`: keys and ids + 1 of a blob's names (a power of two), and how many names it has.
    pub fn new(cap: usize, max: usize, old: Option<(&'static [u64], &'static [u32], u32)>) -> Self {
        let cap = cap.next_power_of_two();
        let base = old.map_or(0, |o| o.2);
        let t = Syms { tabs: std::array::from_fn(|i| { let c = cap << (2 * i); (reserve((c + WIN as usize) * 16) as *mut Slot, c as u64 - 1) }), next: Alone(AtomicU32::new(base)), base, old: old.map(|o| (o.0, o.1)), names: VArr::new(max + FRESH), macs: false.into() };
        if old.is_none() { for (i, n) in PRE.iter().enumerate() { let mut b = [0u8; 40]; b[..n.len()].copy_from_slice(n.as_bytes()); assert_eq!(t.intern(key_of(&b, 0, n.len()), 0), i as u32); } }
        t
    }
    pub fn count(&self) -> usize { self.next.0.load(Relaxed) as usize }
    #[inline]
    pub fn intern(&self, key: u64, off: u32) -> u32 {
        let h = home(key);
        for &(t, mask) in &self.tabs {
            let mut i = h & mask;
            let end = i + WIN;
            while i < end {
                let s = unsafe { &*t.add(i as usize) };
                let cur = s.key.load(Acquire);
                if cur == key { loop { let id = s.id.load(Acquire); if id != 0 { return id - 1; } std::hint::spin_loop(); } }
                if cur == 0 {
                    if s.key.compare_exchange(0, key, AcqRel, Acquire).is_err() { continue; }
                    return self.add(s, key, off);
                }
                i += 1;
            }
        }
        panic!("symbol table full")
    }
    #[inline(never)]
    fn add(&self, s: &Slot, key: u64, off: u32) -> u32 {
        let id = self.known(key).unwrap_or_else(|| { let id = self.next.0.fetch_add(1, Relaxed); self.names.set((id - self.base) as usize, off); id });
        s.id.store(id + 1, Release);
        id
    }
    /// The id of a name in the blob.
    #[inline]
    fn known(&self, key: u64) -> Option<u32> {
        let (keys, ids) = self.old?;
        let mut i = home(key) as usize;
        loop { let j = i & (ids.len() - 1); if ids[j] == 0 { return None; } if keys[j] == key { return Some(ids[j] - 1); } i += 1; }
    }
}

const K1: u64 = 0xa076_1d64_78bd_642f;
const K2: u64 = 0xe703_7ed1_a0b4_28db;
#[inline]
fn rd8(b: &[u8], p: usize) -> u64 {
    debug_assert!(p + 8 <= b.len());
    unsafe { (b.as_ptr().add(p) as *const u64).read_unaligned() }
}
#[inline]
pub fn key_of(b: &[u8], p: usize, n: usize) -> u64 {
    if n <= 8 {
        return rd8(b, p) & (u64::MAX >> (64 - 8 * n as u32));
    }
    let mut h = K1 ^ n as u64;
    let mut q = p;
    while q + 8 < p + n {
        h = mix(h ^ rd8(b, q), K2);
        q += 8;
    }
    mix(h ^ rd8(b, p + n - 8), K1) | 1 << 63
}

#[rustfmt::skip]
static CLASS: [u8; 256] = { // 1 ident-continue, 2 ident-start, 4 digit, 8 whitespace
    let mut t = [0u8; 256]; let mut i = 0;
    while i < 256 { let c = i as u8;
        if c.is_ascii_alphabetic() || c == b'_' { t[i] = 3 } else if c.is_ascii_digit() { t[i] = 5 }
        else if c == b' ' || c >= 9 && c <= 13 { t[i] = 8 } i += 1; }
    t };

pub struct LexErr(pub usize, pub &'static str);

/// `}` and `{` tokens (local indices) whose partner is in another chunk.
#[derive(Default)]
pub struct Loose { pub close: Vec<u32>, pub open: Vec<u32> }

/// Character-class bitmaps for one 64-byte block.
#[derive(Clone, Copy)]
struct Bits { id: u64, start: u64, nl: u64 }
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn classify(p: *const u8) -> (u64, u64, u64) {
    use std::arch::aarch64::*;
    // Nibble-table classification: bit set in LO[c & 15] & HI[c >> 4] when c is an identifier byte.
    // 1: digits 30-39, 2: 41-4F/61-6F, 4: 50-5A/70-7A, 8: 5F; and for whitespace 16: 09-0D, 32: 20
    const LO: [u8; 16] = [37, 7, 7, 7, 7, 7, 7, 7, 7, 23, 22, 18, 18, 18, 2, 10];
    const HI: [u8; 16] = [16, 0, 32, 1, 2, 12, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    unsafe {
        let v = vld1q_u8_x4(p);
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
        (mask(id(c.0), id(c.1), id(c.2), id(c.3)), mask(ws(c.0), ws(c.1), ws(c.2), ws(c.3)), mask(nl(v.0), nl(v.1), nl(v.2), nl(v.3)))
    }
}
// x86-64 picks its version at compile time, so that it inlines: see .cargo/config.toml.
#[cfg(all(target_arch = "x86_64", target_feature = "avx512bw", target_feature = "avx512vbmi"))]
#[inline(always)]
fn classify(p: *const u8) -> (u64, u64, u64) {
    use std::arch::x86_64::*;
    // Bit 7 set for identifier bytes; VPERMI2B looks up all of ASCII at once.
    static ID: [u8; 128] = { let mut t = [0; 128]; let mut i = 0; while i < 128 { t[i] = (CLASS[i] & 1) << 7 | CLASS[i] & 8; i += 1; } t };
    unsafe {
        let v = _mm512_loadu_si512(p.cast());
        let id = _mm512_permutex2var_epi8(_mm512_loadu_si512(ID.as_ptr().cast()), v, _mm512_loadu_si512(ID.as_ptr().add(64).cast()));
        let (hi, ws) = (_mm512_movepi8_mask(v), _mm512_test_epi8_mask(id, _mm512_set1_epi8(8)));
        (_mm512_movepi8_mask(id) & !hi, ws & !hi, _mm512_cmpeq_epi8_mask(v, _mm512_set1_epi8(10)))
    }
}
#[cfg(all(target_arch = "x86_64", not(all(target_feature = "avx512bw", target_feature = "avx512vbmi"))))]
#[inline(always)]
fn classify(p: *const u8) -> (u64, u64, u64) {
    use std::arch::x86_64::*;
    let mut r = (0, 0, 0);
    for i in 0..4 { unsafe {
        let v = _mm_loadu_si128(p.add(i * 16).cast());
        let c = |x| _mm_set1_epi8(x);
        let within = |x, lo, n| { let d = _mm_sub_epi8(x, c(lo)); _mm_cmpeq_epi8(_mm_min_epu8(d, c(n)), d) }; // lo..=lo+n
        let mask = |x| (_mm_movemask_epi8(x) as u64) << (i * 16);
        let id = _mm_or_si128(_mm_or_si128(within(_mm_or_si128(v, c(32)), b'a' as i8, 25), within(v, b'0' as i8, 9)), _mm_cmpeq_epi8(v, c(b'_' as i8)));
        r = (r.0 | mask(id), r.1 | mask(_mm_or_si128(within(v, 9, 4), _mm_cmpeq_epi8(v, c(32)))), r.2 | mask(_mm_cmpeq_epi8(v, c(10))));
    } }
    r
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn classify(p: *const u8) -> (u64, u64, u64) {
    let (mut a, mut b, mut c) = (0, 0, 0);
    for i in 0..64 { let x = unsafe { *p.add(i) }; a |= ((CLASS[x as usize] & 1) as u64) << i; b |= ((CLASS[x as usize] >> 3 & 1) as u64) << i; c |= ((x == 10) as u64) << i; }
    (a, b, c)
}
/// Punctuation by first byte: token kind, and kind when followed by `=` / by the same byte.
#[rustfmt::skip]
static PUNCT: [[u8; 4]; 128] = { // without `!`: [single, with '=', doubled, special handling]
    let mut t = [[0u8; 4]; 128];
    macro_rules! p { ($c:literal, $a:ident) => { t[$c as usize] = [k::$a as u8, 0, 0, 0] }; ($c:literal, $a:ident, $e:ident) => { t[$c as usize] = [k::$a as u8, k::$e as u8, 0, 0] }; ($c:literal, $a:ident, $e:ident, $d:ident) => { t[$c as usize] = [k::$a as u8, k::$e as u8, k::$d as u8, 0] }; }
    p!(b',', COMMA); p!(b';', SEMI); p!(b'#', HASH); p!(b'@', AT);
    p!(b'=', EQ, EQEQ); p!(b'+', PLUS, ADDEQ); p!(b'*', STAR, MULEQ); p!(b'%', PCT, REMEQ); p!(b'^', XOR, XOREQ);
    p!(b'&', AND, ANDEQ, ANDAND); p!(b'|', OR, OREQ, OROR); p!(b'-', MINUS, SUBEQ); p!(b'<', LT, LE, SHL); p!(b'>', GT, GE, SHR);
    p!(b':', COLON); t[b':' as usize][2] = k::PATH as u8; p!(b'.', DOT); t[b'.' as usize][2] = k::DOT2 as u8;
    t };

/// Lexes `src[p..end]`; `src` must be followed by at least 128 NUL bytes. Tokens go to `out`.
/// `pos` optionally receives byte offsets (diagnostics only). Returns the token count (without EOF).
///
/// Works on bitmaps: one bit per token start (identifier runs, and every punctuation byte), so
/// whitespace costs nothing and identifier lengths come from a count-trailing-zeros.
pub fn lex(src: &[u8], begin: usize, end: usize, out: *mut u32, syms: &Syms, pos: Option<&mut Vec<u32>>, loose: Option<&mut Loose>) -> Result<usize, LexErr> {
    if pos.is_some() { lex1::<true>(src, begin, end, out, syms, pos, loose) } else { lex1::<false>(src, begin, end, out, syms, None, loose) }
}
/// `POS`: `pos` is there.
fn lex1<const POS: bool>(src: &[u8], begin: usize, end: usize, out: *mut u32, syms: &Syms, mut pos: Option<&mut Vec<u32>>, mut loose: Option<&mut Loose>) -> Result<usize, LexErr> {
    let mut n = 0usize;
    let mut open: Vec<u32> = Vec::with_capacity(64);
    macro_rules! at { ($i:expr) => { unsafe { *src.get_unchecked($i) } }; }
    macro_rules! push { ($t:expr, $s:expr) => {{ let t = $t; unsafe { *out.add(n) = t }; if POS { if let Some(v) = &mut pos { v.push($s as u32) } } n += 1; }}; }
    let mut base = begin;
    let mut b;
    // Loads the block at `base`; `$from` is the first position that still counts.
    macro_rules! block { ($from:expr) => {{
        let (id, ws, nl) = classify(unsafe { src.as_ptr().add(base) });
        let prev = base > begin && CLASS[at!(base - 1) as usize] & 1 != 0;
        b = Bits { id, start: !ws & !(id & (id << 1 | prev as u64)), nl };
        if $from > base { b.start &= !0 << ($from - base); }
        if end < base + 64 { b.start &= if end > base { !(!0 << (end - base)) } else { 0 }; }
    }}; }
    // Continues after a token that ended at `$e`, which may lie blocks ahead.
    macro_rules! seek { ($e:expr) => {{ let e = $e; if e - base < 64 { b.start &= !0 << (e - base); } else { base += (e - base) & !63; block!(e); } }}; }
    block!(begin);
    let mut tail = begin;
    loop {
        while b.start == 0 { base += 64; if base >= end { break; } block!(base); }
        if b.start == 0 { break; }
        let off = b.start.trailing_zeros() as usize;
        let st = base + off;
        let c = at!(st);
        if b.id >> off & 1 != 0 {
            // Identifier, keyword or number: the run ends at the next clear bit.
            b.start &= b.start - 1;
            let mut len = (!(b.id >> off)).trailing_zeros() as usize;
            if off + len >= 64 { let mut e = st + len; while CLASS[at!(e) as usize] & 1 != 0 { e += 1; } len = e - st; seek!(e); }
            let e = st + len;
            tail = e;
            if c > b'9' {
                if matches!(c, b'b' | b'r' | b'c') && len <= 2 && matches!(at!(e), b'"' | b'#') && !(len == 1 && c == b'b') {
                    // r".." r#".."# br".." c".." cr".." r#name
                    if let Some((kind, f)) = raw(src, st, e)? {
                        if kind == k::IDENT { let key = key_of(src, e + 1, f - e - 1); push!(tok(k::IDENT, syms.intern(key, e as u32 + 1)), st); } // `r#self` cannot be
                        else { push!(tok(kind, syms.intern(key_of(src, st, f - st) | 1 << 63, st as u32)), st); }
                        tail = f; seek!(f); continue;
                    }
                }
                if c == b'b' && len == 1 && (at!(e) == b'"' || at!(e) == b'\'') {
                    let f = if at!(e) == b'"' { let f = skip_str(src, e)?; push!(tok(k::BSTR, syms.intern(key_of(src, st, f - st) | 1 << 63, st as u32)), st); f }
                        else { let (v, f) = char_lit(src, e + 1)?; if at!(f) != b'\'' { return Err(LexErr(st, "bad byte literal")); } push!(tok(k::BYTE, v), st); f + 1 };
                    tail = f;
                    seek!(f);
                    continue;
                }
                let key = if len <= 8 { rd8(src, st) & (!0u64 >> (64 - 8 * len as u32)) } else { key_of(src, st, len) };
                let id = syms.intern(key, st as u32);
                push!(id << 6 | (k::IDENT + (id < NKW) as u32), st);
            } else {
                // A float: `1.5`, `1.` before neither a name nor `.`, `1e-5`; not after a `.`, as in `x.0.1`.
                let dec = !(c == b'0' && len > 1 && matches!(at!(st + 1), b'x' | b'o' | b'b'));
                if dec && (at!(e) == b'.' && CLASS[at!(e + 1) as usize] & 2 == 0 && at!(e + 1) != b'.' && !(n > 0 && unsafe { *out.add(n - 1) } == k::DOT) || matches!(at!(e - 1), b'e' | b'E') && matches!(at!(e), b'-' | b'+')) {
                    let mut f = e;
                    if at!(f) == b'.' { f += 1; while CLASS[at!(f) as usize] & 1 != 0 { f += 1; } }
                    if matches!(at!(f - 1), b'e' | b'E') && matches!(at!(f), b'-' | b'+') { f += 1; while CLASS[at!(f) as usize] & 1 != 0 { f += 1; } }
                    push!(tok(k::FLOAT, syms.intern(key_of(src, st, f - st) | 1 << 63, st as u32)), st);
                    tail = f; seek!(f); continue;
                }
                let mut v = 0u64;
                let mut p = st;
                while at!(p).is_ascii_digit() { v = v.wrapping_mul(10).wrapping_add((at!(p) - b'0') as u64); p += 1; }
                push!(if p == e && len < 8 { tok(k::INT, v as u32) } else { tok(k::INTBIG, syms.intern(key_of(src, st, len), st as u32)) }, st);
            }
            continue;
        }
        b.start &= b.start - 1;
        let d = at!(st + 1);
        tail = st + 1;
        macro_rules! two { ($k:expr) => {{ push!($k as u32, st); tail = st + 2; if off < 63 { b.start &= b.start - 1; } else { seek!(st + 2); } }}; }
        macro_rules! close { ($k:ident, $o:ident) => {{
            let Some(o) = open.pop() else { return Err(LexErr(st, UNMATCHED)) };
            let ot = unsafe { &mut *out.add(o as usize) };
            if *ot != k::$o { return Err(LexErr(st, "mismatched closing bracket")); }
            *ot = tok(k::$o, n as u32 - o); push!(tok(k::$k, 0), st); }}; }
        match c {
            b'(' => { open.push(n as u32); push!(k::LP, st) }
            b')' => close!(RP, LP),
            b'{' => { open.push(n as u32); push!(k::LC, st) }
            b'}' if open.is_empty() && loose.is_some() => { if let Some(l) = &mut loose { l.close.push(n as u32); } push!(k::RC, st) }
            b'}' => close!(RC, LC),
            b'[' => { open.push(n as u32); push!(k::LB, st) }
            b']' => close!(RB, LB),
            b'/' if d == b'/' => {
                // Line comment: jump to the next newline bit.
                let m = b.nl & !0 << off;
                if m != 0 { let q = m.trailing_zeros(); tail = base + q as usize; b.start &= !0 << q; }
                else { loop { base += 64; if base >= end { tail = end; b.start = 0; break; } let (_, _, nl) = classify(unsafe { src.as_ptr().add(base) }); if nl != 0 { tail = base + nl.trailing_zeros() as usize; block!(tail); break; } } }
            }
            b'/' if d == b'*' => {
                let (mut depth, mut p) = (1, st + 2);
                while depth > 0 {
                    if p >= end { return Err(LexErr(st, "unterminated block comment")); }
                    if at!(p) == b'*' && at!(p + 1) == b'/' { depth -= 1; p += 2; } else if at!(p) == b'/' && at!(p + 1) == b'*' { depth += 1; p += 2; } else { p += 1; }
                }
                tail = p; seek!(p);
            }
            b'/' => if d == b'=' { two!(k::DIVEQ) } else { push!(k::SLASH, st) },
            b'"' => {
                if st > begin && CLASS[at!(st - 1) as usize] & 1 != 0 { if let Some(q) = prefix(src, begin, st) { return Err(LexErr(q, "unknown literal prefix")); } }
                let p = skip_str(src, st)?; push!(tok(k::STR, syms.intern(key_of(src, st, p - st) | 1 << 63, st as u32)), st); tail = p; seek!(p);
            }
            b'\'' => {
                let mut p = st + 1;
                if CLASS[d as usize] & 2 != 0 && at!(st + 2) != b'\'' {
                    while CLASS[at!(p) as usize] & 1 != 0 { p += 1; }
                    push!(tok(k::LIFE, syms.intern(key_of(src, st + 1, p - st - 1), st as u32 + 1)), st);
                } else {
                    let (v, e) = char_lit(src, p)?;
                    if at!(e) != b'\'' { return Err(LexErr(st, "bad char literal")); }
                    p = e + 1; push!(tok(k::CHAR, v), st);
                }
                tail = p; seek!(p);
            }
            _ => {
                if c >= 128 { return Err(LexErr(st, "unexpected character")); }
                let t = PUNCT[c as usize];
                if t[0] == 0 {
                    if c == b'!' { if d == b'=' { two!(k::NE) } else { bang(out, n, syms, if POS { None } else { Some((src, st)) }); push!(k::BANG, st) } } else { push!(odd_tok(c, st)?, st) }
                    continue;
                }
                if d == b'=' && t[1] != 0 { two!(t[1]) }
                else if d == c && t[2] != 0 {
                    let e = at!(st + 2);
                    if e == b'=' && (c == b'<' || c == b'>' || c == b'.') { push!(match c { b'<' => k::SHLEQ, b'>' => k::SHREQ, _ => k::DOT2EQ }, st); tail = st + 3; seek!(st + 3); } else { two!(t[2]) }
                }
                else if d == b'>' && (c == b'-' || c == b'=') { two!(if c == b'-' { k::ARROW } else { k::FATARROW }) }
                else { push!(t[0] as u32, st) }
            }
        }
    }
    if tail > end { return Err(LexErr(end, "token straddles chunk")); }
    if let Some(l) = loose { l.open = open; } else if let Some(&o) = open.last() {
        let at = pos.map_or(end, |v| v[o as usize] as usize);
        return Err(LexErr(at, "unclosed bracket"));
    }
    unsafe { *out.add(n) = k::EOF };
    Ok(n)
}

/// A literal or name with a prefix whose letters end at `e`: its kind and end.
#[cold]
fn raw(src: &[u8], st: usize, e: usize) -> Result<Option<(u32, usize)>, LexErr> {
    let kind = match &src[st..e] { b"r" => k::STR, b"br" => k::BSTR, b"c" | b"cr" => k::CSTR, _ => return Ok(None) };
    if &src[st..e] == b"c" { return if src[e] == b'"' { Ok(Some((kind, skip_str(src, e)?))) } else { Ok(None) }; }
    let mut h = e;
    while src[h] == b'#' { h += 1; }
    let n = h - e;
    if src[h] != b'"' {
        if n != 1 || src[st] != b'r' || e != st + 1 || CLASS[src[h] as usize] & 2 == 0 { return Ok(None); }
        while CLASS[src[h] as usize] & 1 != 0 { h += 1; }
        return Ok(Some((k::IDENT, h)));
    }
    let mut p = h + 1;
    loop {
        if p + 128 >= src.len() { return Err(LexErr(st, "unterminated string")); }
        if src[p] == b'"' && src[p + 1..p + 1 + n].iter().all(|c| *c == b'#') { return Ok(Some((kind, p + 1 + n))); }
        p += 1;
    }
}
/// Notes that the last token is directly before a `!`, and as its `side` word where it starts (+ 1): `line!` wants to know.
#[cold]
#[inline(never)]
fn bang(out: *mut u32, n: usize, syms: &Syms, at: Option<(&[u8], usize)>) {
    if n == 0 { return; }
    let t = unsafe { &mut *out.add(n - 1) };
    if *t & 63 != k::IDENT { return; }
    *t += k::MACID - k::IDENT;
    if !syms.macs.load(Relaxed) { syms.macs.store(true, Relaxed); }
    let Some((src, mut p)) = at else { return };
    while p > 0 && src[p - 1].is_ascii_whitespace() { p -= 1; }
    let e = p;
    while p > 0 && CLASS[src[p - 1] as usize] & 1 != 0 { p -= 1; }
    // Not known if there is a comment in between.
    if p != e { unsafe { *out.add(n - 1 + XMAX) = p as u32 + 1; } }
}
/// The token for a character that only macros use.
#[cold]
#[inline(never)]
fn odd_tok(c: u8, st: usize) -> Result<u32, LexErr> { Ok(match c { b'$' => odd::DOLLAR, b'?' => odd::QUEST, b'~' => odd::TILDE, _ => return Err(LexErr(st, "unexpected character")) }) }
/// The start of the identifier right before the `"` at `q`, which makes the literal an unknown kind.
#[cold]
fn prefix(src: &[u8], begin: usize, q: usize) -> Option<usize> {
    let n = src[begin..q].iter().rev().take_while(|c| CLASS[**c as usize] & 1 != 0).count();
    // Neither a number nor the name of a lifetime.
    (src[q - n] > b'9' && !(q - n > begin && src[q - n - 1] == b'\'')).then_some(q - n)
}
fn skip_str(src: &[u8], open: usize) -> Result<usize, LexErr> {
    let mut p = open + 1;
    loop {
        match src[p] {
            b'"' => return Ok(p + 1),
            b'\\' => p += 2,
            0 if p + 128 >= src.len() => return Err(LexErr(open, "unterminated string")),
            _ => p += 1,
        }
    }
}
/// Decodes one (possibly escaped) character at `p`; returns the value and the following offset.
pub fn char_lit(src: &[u8], p: usize) -> Result<(u32, usize), LexErr> {
    let c = src[p];
    if c != b'\\' {
        if c < 0x80 { return Ok((c as u32, p + 1)); }
        let n = if c >= 0xf0 { 4 } else if c >= 0xe0 { 3 } else { 2 };
        return match std::str::from_utf8(&src[p..p + n]) { Ok(s) => Ok((s.chars().next().unwrap() as u32, p + n)), _ => Err(LexErr(p, "invalid UTF-8")) };
    }
    let hex = |c: u8| (c as char).to_digit(16).ok_or(LexErr(p, "bad escape"));
    Ok(match src[p + 1] {
        b'n' => (10, p + 2), b'r' => (13, p + 2), b't' => (9, p + 2), b'0' => (0, p + 2),
        b'\\' => (92, p + 2), b'\'' => (39, p + 2), b'"' => (34, p + 2),
        b'x' => (hex(src[p + 2])? * 16 + hex(src[p + 3])?, p + 4),
        b'u' if src[p + 2] == b'{' => {
            let (mut v, mut q) = (0, p + 3);
            while src[q] != b'}' { if src[q] != b'_' { v = v << 4 | hex(src[q])?; } q += 1; if q > p + 12 { return Err(LexErr(p, "bad escape")); } }
            (v, q + 1)
        }
        _ => return Err(LexErr(p, "unknown escape")),
    })
}
/// Bytes of a string literal starting at `off` (`"..."` or `b"..."`).
pub fn str_bytes(src: &[u8], off: usize) -> Vec<u8> {
    let byte = src[off] == b'b';
    let mut p = off + 1 + byte as usize;
    let mut v = vec![];
    while src[p] != b'"' {
        if src[p] == b'\\' {
            let x = src[p + 1] == b'x';
            let Ok((c, e)) = char_lit(src, p) else { break };
            if byte || x { v.push(c as u8) } else { v.extend(char::from_u32(c).unwrap_or('?').encode_utf8(&mut [0; 4]).as_bytes()) }
            p = e;
        } else { v.push(src[p]); p += 1; }
    }
    v
}
/// Value and suffix symbol of an INTBIG literal at `off`.
pub fn int_lit(src: &[u8], off: usize) -> Option<(u64, u32)> {
    let mut e = off;
    while CLASS[src[e] as usize] & 1 != 0 { e += 1; }
    let t = &src[off..e];
    let (radix, body) = match t { [b'0', b'x', r @ ..] => (16, r), [b'0', b'o', r @ ..] => (8, r), [b'0', b'b', r @ ..] => (2, r), _ => (10, t) };
    let cut = body.iter().position(|&c| c != b'_' && (c as char).to_digit(radix).is_none()).unwrap_or(body.len());
    let mut v = 0u64;
    let mut any = false;
    for &c in &body[..cut] { if c != b'_' { any = true; v = v.checked_mul(radix as u64)?.checked_add((c as char).to_digit(radix)? as u64)?; } }
    if !any { return None; }
    let suf = &body[cut..];
    if suf.is_empty() { return Some((v, 0)); }
    (s::I8..=s::USIZE).find(|&i| PRE[i as usize].as_bytes() == suf).map(|i| (v, i))
}

