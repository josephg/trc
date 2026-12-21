//! SHA-256 with the arm64 crypto extension, hashing two pages at a time to hide instruction latency.
use std::arch::aarch64::*;

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
const INIT: [u32; 8] =
    [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
pub type Hash = [u8; 32];

/// The hash of every `page`-sized piece; the last one may be short.
pub fn hash_pages(data: &[u8], page: usize) -> Vec<Hash> {
    let mut out = Vec::with_capacity(data.len().div_ceil(page));
    let mut pairs = data.chunks_exact(2 * page);
    for pair in &mut pairs {
        let (a, b) = pair.split_at(page);
        // SAFETY: every arm64 Mac has the sha2 extension.
        out.extend(unsafe { hash_lanes([a, b]) });
    }
    out.extend(pairs.remainder().chunks(page).map(hash));
    out
}
pub fn hash(data: &[u8]) -> Hash {
    // SAFETY: as above.
    unsafe { hash_lanes([data])[0] }
}

/// Hashes N buffers of equal length.
#[target_feature(enable = "sha2,neon")]
unsafe fn hash_lanes<const N: usize>(data: [&[u8]; N]) -> [Hash; N] {
    let mut abcd = [vld1q_u32(INIT.as_ptr()); N];
    let mut efgh = [vld1q_u32(INIT.as_ptr().add(4)); N];
    let len = data[0].len();
    let full = len / 64 * 64;
    for i in (0..full).step_by(64) {
        blocks(&mut abcd, &mut efgh, std::array::from_fn(|l| data[l][i..i + 64].as_ptr()));
    }
    let rest = len - full;
    let padded = if rest < 56 { 64 } else { 128 };
    let tails: [[u8; 128]; N] = std::array::from_fn(|l| {
        let mut t = [0; 128];
        t[..rest].copy_from_slice(&data[l][full..]);
        t[rest] = 0x80;
        t[padded - 8..padded].copy_from_slice(&(len as u64 * 8).to_be_bytes());
        t
    });
    for i in (0..padded).step_by(64) {
        blocks(&mut abcd, &mut efgh, std::array::from_fn(|l| tails[l][i..i + 64].as_ptr()));
    }
    let mut out = [[0; 32]; N];
    for l in 0..N {
        vst1q_u8(out[l].as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(abcd[l])));
        vst1q_u8(out[l].as_mut_ptr().add(16), vrev32q_u8(vreinterpretq_u8_u32(efgh[l])));
    }
    out
}

/// One 64-byte block per lane.
#[inline]
#[target_feature(enable = "sha2,neon")]
unsafe fn blocks<const N: usize>(abcd: &mut [uint32x4_t; N], efgh: &mut [uint32x4_t; N], p: [*const u8; N]) {
    let (mut a, mut e) = (*abcd, *efgh);
    let mut w = [[vdupq_n_u32(0); 4]; N];
    for l in 0..N {
        for (i, w) in w[l].iter_mut().enumerate() {
            *w = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p[l].add(i * 16))));
        }
    }
    for round in 0..16 {
        let k = vld1q_u32(K.as_ptr().add(round * 4));
        let i = round % 4;
        for l in 0..N {
            if round >= 4 {
                let w = &mut w[l];
                w[i] = vsha256su1q_u32(vsha256su0q_u32(w[i], w[(i + 1) % 4]), w[(i + 2) % 4], w[(i + 3) % 4]);
            }
            let wk = vaddq_u32(w[l][i], k);
            let next = vsha256hq_u32(a[l], e[l], wk);
            e[l] = vsha256h2q_u32(e[l], a[l], wk);
            a[l] = next;
        }
    }
    for l in 0..N {
        abcd[l] = vaddq_u32(abcd[l], a[l]);
        efgh[l] = vaddq_u32(efgh[l], e[l]);
    }
}
