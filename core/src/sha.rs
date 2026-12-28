//! SHA-256 with the ARMv8 or x86 SHA instructions, `N` equal-length messages interleaved to hide latency.
#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{uint32x4_t as V, *};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__m128i as V, *};

const ROUNDS: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];
/// The same by fours, as they are added.
const K: [[u32; 4]; 16] = *ROUNDS.as_chunks().0.as_array().unwrap();
type Block = [u8; 64];

/// The halves of a quarter of a block.
#[inline]
fn quarter(b: &Block, i: usize) -> [u64; 2] {
    let halves = b.as_chunks().0;
    [halves[2 * i], halves[2 * i + 1]].map(u64::from_le_bytes)
}

/// The hash of each of these messages, which have the same length.
pub fn sha256<const N: usize>(messages: [&[u8]; N]) -> [[u8; 32]; N] {
    #[cfg(target_arch = "aarch64")]
    let there = std::arch::is_aarch64_feature_detected!("sha2");
    #[cfg(target_arch = "x86_64")]
    let there = is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1");
    assert!(there, "this CPU has no SHA instructions");
    // SAFETY: that is all that `lanes` asks for.
    unsafe { lanes(messages) }
}

/// The state is two vectors whose layout is up to the architecture: `init`, `block` and `digest` agree on it.
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "sha2"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sha,sse4.1"))]
fn lanes<const N: usize>(messages: [&[u8]; N]) -> [[u8; 32]; N] {
    const INIT: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let (a, e) = init(&INIT);
    let (mut a, mut e) = ([a; N], [e; N]);
    let len = messages[0].len();
    assert!(messages.iter().all(|m| m.len() == len));
    let whole = messages.map(|m| m.as_chunks::<64>());
    for i in 0..len / 64 {
        block(&mut a, &mut e, whole.map(|(blocks, _)| &blocks[i]));
    }
    // What is left, a bit that is set, zeros, and the length in bits.
    let blocks = if len % 64 < 56 { 1 } else { 2 };
    let ends = whole.map(|(_, rest)| {
        let mut end = [0; 128];
        end[..rest.len()].copy_from_slice(rest);
        end[rest.len()] = 0x80;
        end[blocks * 64 - 8..blocks * 64].copy_from_slice(&(len as u64 * 8).to_be_bytes());
        end
    });
    for i in 0..blocks {
        block(&mut a, &mut e, ends.each_ref().map(|end| &end.as_chunks().0[i]));
    }
    std::array::from_fn(|l| *digest(a[l], e[l]).map(u64::to_le_bytes).as_flattened().as_array().unwrap())
}

// ARM: ABCD and EFGH, `a` and `e` in the lowest lanes.
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "neon")]
fn four(w: &[u32; 4]) -> V {
    let two = |a, b| vcreate_u32(a as u64 | (b as u64) << 32);
    vcombine_u32(two(w[0], w[1]), two(w[2], w[3]))
}
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "neon")]
fn init(s: &[u32; 8]) -> (V, V) {
    (four(s.first_chunk().unwrap()), four(s.last_chunk().unwrap()))
}
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "neon")]
fn digest(a: V, e: V) -> [u64; 4] {
    let [a, e] = [a, e].map(|x| vreinterpretq_u64_u8(vrev32q_u8(vreinterpretq_u8_u32(x))));
    [vgetq_lane_u64::<0>(a), vgetq_lane_u64::<1>(a), vgetq_lane_u64::<0>(e), vgetq_lane_u64::<1>(e)]
}
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "sha2")]
fn block<const N: usize>(sa: &mut [V; N], se: &mut [V; N], p: [&Block; N]) {
    let (mut a, mut e) = (*sa, *se);
    let mut w: [[V; N]; 4] = std::array::from_fn(|i| {
        p.map(|p| {
            let [low, high] = quarter(p, i);
            vreinterpretq_u32_u8(vrev32q_u8(vcombine_u8(vcreate_u8(low), vcreate_u8(high))))
        })
    });
    for r in 0..4 {
        for i in 0..4 {
            let k = four(&K[4 * r + i]);
            for l in 0..N {
                if r > 0 {
                    // four more schedule words, from the previous sixteen
                    let (w1, w2, w3) = (w[(i + 1) % 4][l], w[(i + 2) % 4][l], w[(i + 3) % 4][l]);
                    w[i][l] = vsha256su1q_u32(vsha256su0q_u32(w[i][l], w1), w2, w3);
                }
                let wk = vaddq_u32(w[i][l], k);
                let na = vsha256hq_u32(a[l], e[l], wk);
                e[l] = vsha256h2q_u32(e[l], a[l], wk);
                a[l] = na;
            }
        }
    }
    for l in 0..N {
        sa[l] = vaddq_u32(sa[l], a[l]);
        se[l] = vaddq_u32(se[l], e[l]);
    }
}

// x86: ABEF and CDGH, `a` and `c` in the highest lanes.
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse4.1")]
fn init(s: &[u32; 8]) -> (V, V) {
    let v = |i: [usize; 4]| _mm_set_epi32(s[i[0]] as i32, s[i[1]] as i32, s[i[2]] as i32, s[i[3]] as i32);
    (v([0, 1, 4, 5]), v([2, 3, 6, 7]))
}
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse4.1")]
fn digest(abef: V, cdgh: V) -> [u64; 4] {
    let rev = _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f);
    let [abef, cdgh] = [abef, cdgh].map(|x| _mm_shuffle_epi8(x, rev));
    let half = |x| [_mm_extract_epi64::<0>(x) as u64, _mm_extract_epi64::<1>(x) as u64];
    let ([ab, ef], [cd, gh]) = (half(abef), half(cdgh));
    [ab, cd, ef, gh]
}
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sha,sse4.1")]
fn block<const N: usize>(sa: &mut [V; N], se: &mut [V; N], p: [&Block; N]) {
    let (mut a, mut e) = (*sa, *se);
    let swap = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
    let mut w: [[V; N]; 4] = std::array::from_fn(|i| {
        p.map(|p| {
            let [low, high] = quarter(p, i);
            _mm_shuffle_epi8(_mm_set_epi64x(high as i64, low as i64), swap)
        })
    });
    for r in 0..4 {
        for i in 0..4 {
            let k = K[4 * r + i].map(|k| k as i32);
            let k = _mm_set_epi32(k[3], k[2], k[1], k[0]);
            for l in 0..N {
                if r > 0 {
                    // four more schedule words, from the previous sixteen
                    let (w1, w2, w3) = (w[(i + 1) % 4][l], w[(i + 2) % 4][l], w[(i + 3) % 4][l]);
                    w[i][l] = _mm_sha256msg2_epu32(
                        _mm_add_epi32(_mm_sha256msg1_epu32(w[i][l], w1), _mm_alignr_epi8::<4>(w3, w2)),
                        w3,
                    );
                }
                let wk = _mm_add_epi32(w[i][l], k);
                e[l] = _mm_sha256rnds2_epu32(e[l], a[l], wk);
                a[l] = _mm_sha256rnds2_epu32(a[l], e[l], _mm_shuffle_epi32::<0x0e>(wk));
            }
        }
    }
    for l in 0..N {
        sa[l] = _mm_add_epi32(sa[l], a[l]);
        se[l] = _mm_add_epi32(se[l], e[l]);
    }
}

#[test]
fn matches_the_standard() {
    let hex = |h: [u8; 32]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let m: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
    assert_eq!(hex(sha256([b"abc"])[0]), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    for n in [0, 55, 56, 63, 64, 65, 500] {
        let (x, y) = (&m[..n], &m[n..2 * n]);
        assert_eq!(sha256([x, y]), [sha256([x])[0], sha256([y])[0]]);
    }
}
