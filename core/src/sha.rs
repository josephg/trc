//! SHA-256 with the ARMv8 or x86 SHA instructions, `N` equal-length messages interleaved to hide latency.
#![allow(clippy::all, unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{uint32x4_t as V, *};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__m128i as V, *};
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// The state is two vectors whose layout is up to the architecture: `init`, `block` and `digest` agree on it.
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "sha2,neon"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sha,sse4.1"))]
pub unsafe fn sha256_lanes<const N: usize>(d: [&[u8]; N]) -> [[u8; 32]; N] {
    #[cfg(target_arch = "x86_64")]
    assert!(is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1"), "this CPU has no SHA instructions");
    const INIT: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let (a, e) = init(&INIT);
    let (mut a, mut e) = ([a; N], [e; N]);
    let len = d[0].len();
    for l in 0..N {
        assert_eq!(d[l].len(), len)
    }
    let mut p = [std::ptr::null(); N];
    for l in 0..N {
        p[l] = d[l].as_ptr()
    }
    for _ in 0..len / 64 {
        block(&mut a, &mut e, &p);
        for l in 0..N {
            p[l] = p[l].add(64)
        }
    }
    let r = len % 64;
    let n = if r < 56 { 64 } else { 128 };
    let mut t = [[0u8; 128]; N];
    for l in 0..N {
        t[l][..r].copy_from_slice(&d[l][len - r..]);
        t[l][r] = 0x80;
        t[l][n - 8..n].copy_from_slice(&(len as u64 * 8).to_be_bytes());
        p[l] = t[l].as_ptr();
    }
    for _ in 0..n / 64 {
        block(&mut a, &mut e, &p);
        for l in 0..N {
            p[l] = p[l].add(64)
        }
    }
    let mut o = [[0u8; 32]; N];
    for l in 0..N {
        digest(a[l], e[l], &mut o[l])
    }
    o
}

// ARM: ABCD and EFGH, `a` and `e` in the lowest lanes.
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "neon")]
unsafe fn init(s: &[u32; 8]) -> (V, V) {
    (vld1q_u32(s.as_ptr()), vld1q_u32(s.as_ptr().add(4)))
}
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "neon")]
unsafe fn digest(a: V, e: V, o: &mut [u8; 32]) {
    vst1q_u8(o.as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(a)));
    vst1q_u8(o.as_mut_ptr().add(16), vrev32q_u8(vreinterpretq_u8_u32(e)));
}
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "sha2,neon")]
unsafe fn block<const N: usize>(sa: &mut [V; N], se: &mut [V; N], p: &[*const u8; N]) {
    let (mut a, mut e) = (*sa, *se);
    let z = vdupq_n_u32(0);
    let (mut w0, mut w1, mut w2, mut w3) = ([z; N], [z; N], [z; N], [z; N]);
    for l in 0..N {
        let ld = |i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p[l].add(i))));
        w0[l] = ld(0);
        w1[l] = ld(16);
        w2[l] = ld(32);
        w3[l] = ld(48);
    }
    macro_rules! rnd {
        ($i:expr, $w:ident) => {
            let k = vld1q_u32(K.as_ptr().add($i * 4));
            for l in 0..N {
                let wk = vaddq_u32($w[l], k);
                let na = vsha256hq_u32(a[l], e[l], wk);
                e[l] = vsha256h2q_u32(e[l], a[l], wk);
                a[l] = na;
            }
        };
    }
    macro_rules! sched {
        ($a:ident, $b:ident, $c:ident, $d:ident) => {
            for l in 0..N {
                $a[l] = vsha256su1q_u32(vsha256su0q_u32($a[l], $b[l]), $c[l], $d[l]);
            }
        };
    }
    macro_rules! four {
        ($i:expr) => {
            rnd!($i, w0);
            rnd!($i + 1, w1);
            rnd!($i + 2, w2);
            rnd!($i + 3, w3);
        };
    }
    macro_rules! next {
        () => {
            sched!(w0, w1, w2, w3);
            sched!(w1, w2, w3, w0);
            sched!(w2, w3, w0, w1);
            sched!(w3, w0, w1, w2);
        };
    }
    four!(0);
    next!();
    four!(4);
    next!();
    four!(8);
    next!();
    four!(12);
    for l in 0..N {
        sa[l] = vaddq_u32(sa[l], a[l]);
        se[l] = vaddq_u32(se[l], e[l]);
    }
}

// x86: ABEF and CDGH, `a` and `c` in the highest lanes.
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn init(s: &[u32; 8]) -> (V, V) {
    let v = |i: [usize; 4]| _mm_set_epi32(s[i[0]] as i32, s[i[1]] as i32, s[i[2]] as i32, s[i[3]] as i32);
    (v([0, 1, 4, 5]), v([2, 3, 6, 7]))
}
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn digest(abef: V, cdgh: V, o: &mut [u8; 32]) {
    let rev = _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f);
    let (x, y) = (_mm_shuffle_epi8(abef, rev), _mm_shuffle_epi8(cdgh, rev));
    _mm_storeu_si128(o.as_mut_ptr().cast(), _mm_unpacklo_epi64(x, y));
    _mm_storeu_si128(o.as_mut_ptr().add(16).cast(), _mm_unpackhi_epi64(x, y));
}
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn block<const N: usize>(sa: &mut [V; N], se: &mut [V; N], p: &[*const u8; N]) {
    let (mut a, mut e) = (*sa, *se);
    let mut w = [[_mm_setzero_si128(); N]; 4];
    let swap = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
    for i in 0..4 {
        for l in 0..N {
            w[i][l] = _mm_shuffle_epi8(_mm_loadu_si128(p[l].add(i * 16).cast()), swap);
        }
    }
    macro_rules! rnd {
        ($r:expr, $i:expr) => {
            let k = _mm_loadu_si128(K.as_ptr().add(($r + $i) * 4).cast());
            for l in 0..N {
                if $r > 0 {
                    // four more schedule words, from the previous sixteen
                    let (w1, w2, w3) = (w[($i + 1) % 4][l], w[($i + 2) % 4][l], w[($i + 3) % 4][l]);
                    w[$i][l] = _mm_sha256msg2_epu32(
                        _mm_add_epi32(_mm_sha256msg1_epu32(w[$i][l], w1), _mm_alignr_epi8::<4>(w3, w2)),
                        w3,
                    );
                }
                let wk = _mm_add_epi32(w[$i][l], k);
                e[l] = _mm_sha256rnds2_epu32(e[l], a[l], wk);
                a[l] = _mm_sha256rnds2_epu32(a[l], e[l], _mm_shuffle_epi32::<0x0e>(wk));
            }
        };
    }
    macro_rules! four {
        ($r:expr) => {
            rnd!($r, 0);
            rnd!($r, 1);
            rnd!($r, 2);
            rnd!($r, 3);
        };
    }
    four!(0);
    four!(4);
    four!(8);
    four!(12);
    for l in 0..N {
        sa[l] = _mm_add_epi32(sa[l], a[l]);
        se[l] = _mm_add_epi32(se[l], e[l]);
    }
}

#[test]
fn matches_the_standard() {
    let hex = |h: [u8; 32]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let m: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
    unsafe {
        assert_eq!(hex(sha256_lanes([b"abc"])[0]), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        for n in [0, 55, 56, 63, 64, 65, 500] {
            let (x, y) = (&m[..n], &m[n..2 * n]);
            assert_eq!(sha256_lanes([x, y]), [sha256_lanes([x])[0], sha256_lanes([y])[0]]);
        }
    }
}
