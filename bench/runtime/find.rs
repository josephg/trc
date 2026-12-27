// Looks for words in a text as the crate memchr does it: generic over vectors, all of it `#[inline(always)]`, and one fn at the end that
// has the features. Then what is around it: lines, numbers, text that is checked for UTF-8.
#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::{io::Write, time::Instant};

trait Vector: Copy {
    const BYTES: usize;
    unsafe fn splat(b: u8) -> Self;
    unsafe fn load(p: *const u8) -> Self;
    unsafe fn same(self, o: Self) -> Self;
    unsafe fn both(self, o: Self) -> Self;
    unsafe fn mask(self) -> u64;
}
#[cfg(target_arch = "x86_64")]
impl Vector for __m128i {
    const BYTES: usize = 16;
    #[inline(always)] unsafe fn splat(b: u8) -> Self { _mm_set1_epi8(b as i8) }
    #[inline(always)] unsafe fn load(p: *const u8) -> Self { _mm_loadu_si128(p.cast()) }
    #[inline(always)] unsafe fn same(self, o: Self) -> Self { _mm_cmpeq_epi8(self, o) }
    #[inline(always)] unsafe fn both(self, o: Self) -> Self { _mm_and_si128(self, o) }
    #[inline(always)] unsafe fn mask(self) -> u64 { _mm_movemask_epi8(self) as u32 as u64 }
}
#[cfg(target_arch = "x86_64")]
impl Vector for __m256i {
    const BYTES: usize = 32;
    #[inline(always)] unsafe fn splat(b: u8) -> Self { _mm256_set1_epi8(b as i8) }
    #[inline(always)] unsafe fn load(p: *const u8) -> Self { _mm256_loadu_si256(p.cast()) }
    #[inline(always)] unsafe fn same(self, o: Self) -> Self { _mm256_cmpeq_epi8(self, o) }
    #[inline(always)] unsafe fn both(self, o: Self) -> Self { _mm256_and_si256(self, o) }
    #[inline(always)] unsafe fn mask(self) -> u64 { _mm256_movemask_epi8(self) as u32 as u64 }
}
#[cfg(target_arch = "aarch64")]
impl Vector for uint8x16_t {
    const BYTES: usize = 16;
    #[inline(always)] unsafe fn splat(b: u8) -> Self { vdupq_n_u8(b) }
    #[inline(always)] unsafe fn load(p: *const u8) -> Self { vld1q_u8(p) }
    #[inline(always)] unsafe fn same(self, o: Self) -> Self { vceqq_u8(self, o) }
    #[inline(always)] unsafe fn both(self, o: Self) -> Self { vandq_u8(self, o) }
    #[inline(always)] unsafe fn mask(self) -> u64 {
        // Four bits for each byte, of which one stays.
        vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(self)))) & 0x1111_1111_1111_1111
    }
}
const STEP: u32 = if cfg!(target_arch = "aarch64") { 4 } else { 1 };

/// Two bytes of the word that are seldom, and where they are.
#[derive(Clone, Copy)]
struct Pair { a: u8, b: u8, i: u8, j: u8 }
#[derive(Clone, Copy)]
struct Finder<V> { pair: Pair, a: V, b: V }
impl<V: Vector> Finder<V> {
    #[inline(always)]
    unsafe fn new(pair: Pair) -> Self { Finder { pair, a: V::splat(pair.a), b: V::splat(pair.b) } }
    #[inline(always)]
    unsafe fn chunk(&self, at: *const u8) -> u64 {
        let x = V::load(at.add(self.pair.i as usize)).same(self.a);
        let y = V::load(at.add(self.pair.j as usize)).same(self.b);
        x.both(y).mask()
    }
    #[inline(always)]
    unsafe fn hits(&self, start: *const u8, at: *const u8, end: *const u8, word: &[u8], mut mask: u64) -> Option<usize> {
        while mask != 0 {
            let here = at.add((mask.trailing_zeros() / STEP) as usize);
            if end.offset_from(here) as usize >= word.len() && equal(here, word) {
                return Some(here.offset_from(start) as usize);
            }
            mask &= mask - 1;
        }
        None
    }
    #[inline(always)]
    unsafe fn find(&self, text: &[u8], word: &[u8]) -> Option<usize> {
        let (start, end) = (text.as_ptr(), text.as_ptr().add(text.len()));
        let room = V::BYTES + self.pair.i.max(self.pair.j) as usize;
        if text.len() < room {
            return text.windows(word.len()).position(|w| w == word);
        }
        let (mut at, last) = (start, end.sub(room));
        while at <= last {
            let mask = self.chunk(at);
            if mask != 0 {
                if let Some(i) = self.hits(start, at, end, word, mask) { return Some(i); }
            }
            at = at.add(V::BYTES);
        }
        let mask = self.chunk(last);
        self.hits(start, last, end, word, mask)
    }
}
#[inline(always)]
unsafe fn equal(p: *const u8, word: &[u8]) -> bool {
    let (mut i, n) = (0, word.len());
    while i + 4 <= n {
        if p.add(i).cast::<u32>().read_unaligned() != word.as_ptr().add(i).cast::<u32>().read_unaligned() { return false; }
        i += 4;
    }
    while i < n {
        if *p.add(i) != word[i] { return false; }
        i += 1;
    }
    true
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn wide(pair: Pair, text: &[u8], word: &[u8]) -> Option<usize> { Finder::<__m256i>::new(pair).find(text, word) }
#[cfg(target_arch = "x86_64")]
unsafe fn narrow(pair: Pair, text: &[u8], word: &[u8]) -> Option<usize> { Finder::<__m128i>::new(pair).find(text, word) }
#[cfg(target_arch = "aarch64")]
unsafe fn narrow(pair: Pair, text: &[u8], word: &[u8]) -> Option<usize> { Finder::<uint8x16_t>::new(pair).find(text, word) }

fn find(text: &[u8], word: &[u8], wide_too: bool) -> Option<usize> {
    let seldom = |b: u8| match b { b'e' | b't' | b'a' | b' ' => 9, b'n' | b'r' | b'o' | b's' => 7, b'a'..=b'z' => 4, _ => 1 };
    let mut order: Vec<usize> = (0..word.len()).collect();
    order.sort_by_key(|i| seldom(word[*i]));
    let pair = Pair { a: word[order[0]], b: word[order[1]], i: order[0] as u8, j: order[1] as u8 };
    #[cfg(target_arch = "x86_64")]
    if wide_too && is_x86_feature_detected!("avx2") {
        return unsafe { wide(pair, text, word) };
    }
    let _ = wide_too;
    unsafe { narrow(pair, text, word) }
}
/// The lines with `word` and their numbers, as `grep -n` writes them.
fn grep(text: &[u8], word: &str, wide_too: bool, out: &mut Vec<u8>) -> usize {
    let (mut at, mut line, mut counted, mut n) = (0, 1, 0, 0);
    while let Some(i) = find(&text[at..], word.as_bytes(), wide_too) {
        let hit = at + i;
        let from = text[..hit].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let to = text[hit..].iter().position(|b| *b == b'\n').map_or(text.len(), |i| hit + i);
        line += text[counted..from].iter().filter(|b| **b == b'\n').count();
        counted = from;
        n += 1;
        if let Ok(s) = std::str::from_utf8(&text[from..to]) { writeln!(out, "{line}:{s}").unwrap(); }
        if to >= text.len() { break; }
        at = to + 1;
    }
    n
}
fn main() {
    let words = ["return", "let", "über", "self", "match", "unsafe", "string", "naïve", "while", "x", "=", "{", "}", "\n", "\n    "];
    let (mut text, mut r) = (String::new(), 12345u64);
    while text.len() < 4 << 20 {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let i = (r >> 33) as usize;
        text.push_str(words[if i % 64 == 0 { i / 64 % 8 } else { 8 + i / 64 % 7 }]);
        text.push(' ');
    }
    let t = Instant::now();
    let (mut out, mut h) = (vec![], 0u64);
    for round in 0..12 {
        for (k, w) in ["return", "unsafe", "über", "nowhere", "string x"].iter().enumerate() {
            out.clear();
            let n = grep(text.as_bytes(), w, round % 3 != 0, &mut out);
            h = out.iter().fold(h ^ (n + k) as u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        }
    }
    println!("{h:x}");
    eprintln!("find {:?}", t.elapsed());
}
