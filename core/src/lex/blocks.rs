//! Blocks of 64 bytes of source, with a bit for each byte.

const WORD: u8 = 1;
const START: u8 = 2;
const DIGIT: u8 = 4;
const BLANK: u8 = 8;
/// What ASCII characters can be.
static CLASS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let c = i as u8;
        if c.is_ascii_alphabetic() || c == b'_' {
            t[i] = WORD | START
        } else if c.is_ascii_digit() {
            t[i] = WORD | DIGIT
        } else if c == b' ' || c >= 9 && c <= 13 {
            t[i] = BLANK
        }
        i += 1;
    }
    t
};
/// May names go on with it?
#[inline(always)]
pub fn word(c: u8) -> bool {
    CLASS[c as usize] & WORD != 0
}
/// May names begin with it?
#[inline(always)]
pub(super) fn starts_name(c: u8) -> bool {
    CLASS[c as usize] & START != 0
}
#[inline(always)]
pub(super) fn digit(c: u8) -> bool {
    CLASS[c as usize] & DIGIT != 0
}

/// The 64 bytes from `p` on. Behind the text that is read there are at least 128 zeros.
#[inline(always)]
pub(super) fn block(src: &[u8], p: usize) -> &[u8; 64] {
    src[p..].first_chunk().expect("behind a text are zeros")
}

/// Which bytes may be in names, which are white space, and which end a line: a bit for each.
#[inline(always)]
pub(super) fn classify(b: &[u8; 64]) -> (u64, u64, u64) {
    let within = |c: u8, first: u8, n: u8| c.wrapping_sub(first) < n;
    (
        bits(b.map(|c| within(c | 32, b'a', 26) | within(c, b'0', 10) | (c == b'_'))),
        bits(b.map(|c| within(c, 9, 5) | (c == b' '))),
        bits(b.map(|c| c == b'\n')),
    )
}

/// The same bools, a bit for each.
#[inline(always)]
fn bits(l: [bool; 64]) -> u64 {
    // The product has the bits of eight of them side by side in its highest byte.
    let eight = |l: &[u8; 8]| (u64::from_le_bytes(*l).wrapping_mul(0x0102_0408_1020_4080) >> 56) as u8;
    let l = l.map(u8::from);
    u64::from_le_bytes(std::array::from_fn(|i| eight(&l.as_chunks().0[i])))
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
                    (bits(word), bits(|x| CLASS[x as usize] & BLANK != 0), bits(|x| x == b'\n')),
                    "byte {c} at {at}"
                );
            }
        }
    }
}
