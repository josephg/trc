// Vectors that live in registers (core/src/vecs.rs) and what forces them into memory: calls, parts, more of them than there are
// registers, loops; and AVX behind a question whether the processor has it.
#[cfg(target_arch = "x86_64")]
mod own {
    use std::arch::x86_64::*;
    pub type V = __m128i;
    pub fn load(p: &[u8; 16]) -> V { unsafe { _mm_loadu_si128(p.as_ptr().cast()) } }
    pub fn add(a: V, b: V) -> V { unsafe { _mm_add_epi8(a, b) } }
    pub fn equal(a: V, b: V) -> V { unsafe { _mm_cmpeq_epi8(a, b) } }
    #[target_feature(enable = "avx2")]
    fn sum32(h: &[u8], x: u8) -> u32 {
        let (v, mut n) = (_mm256_set1_epi8(x as i8), 0);
        for c in h.chunks_exact(32) {
            let a = unsafe { _mm256_loadu_si256(c.as_ptr().cast()) };
            n += (_mm256_movemask_epi8(_mm256_cmpeq_epi8(a, v)) as u32).count_ones();
        }
        n
    }
    pub fn sum(h: &[u8], x: u8) -> u32 {
        // Taken in here, where nobody may use AVX before this question.
        if is_x86_feature_detected!("avx2") { unsafe { sum32(h, x) } } else { h[..h.len() / 32 * 32].iter().filter(|b| **b == x).count() as u32 }
    }
}
#[cfg(target_arch = "aarch64")]
mod own {
    use std::arch::aarch64::*;
    pub type V = uint8x16_t;
    pub fn load(p: &[u8; 16]) -> V { unsafe { vld1q_u8(p.as_ptr()) } }
    pub fn add(a: V, b: V) -> V { unsafe { vaddq_u8(a, b) } }
    pub fn equal(a: V, b: V) -> V { unsafe { vceqq_u8(a, b) } }
    pub fn sum(h: &[u8], x: u8) -> u32 {
        unsafe {
            let (v, one, mut n) = (vdupq_n_u8(x), vdupq_n_u8(1), 0);
            for c in h[..h.len() / 32 * 32].chunks_exact(16) { n += vaddvq_u8(vandq_u8(vceqq_u8(vld1q_u8(c.as_ptr()), v), one)) as u32; }
            n
        }
    }
}
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn run() {
    use own::*;
    #[inline(never)] fn far(x: u32) -> u32 { std::hint::black_box(x) + 1 }
    fn bytes(v: V) -> [u8; 16] { unsafe { std::mem::transmute(v) } }
    // As many at once as no processor has registers for, over calls.
    #[inline(never)]
    fn many(m: &[u8; 16], times: u32) -> [u8; 16] {
        let mut v: [V; 3] = [load(m); 3];
        let (mut a, mut b, mut c, mut d, mut e) = (v[0], add(v[1], v[2]), add(v[0], v[0]), load(m), load(m));
        let (mut f, mut g, mut h, mut i, mut j) = (add(a, b), add(b, c), add(c, d), add(d, e), equal(a, d));
        let mut n = times;
        while n != 0 {
            a = add(a, b); b = add(b, c); c = add(c, d); d = add(d, e); e = add(e, f);
            f = add(f, g); g = add(g, h); h = add(h, i); i = add(i, j); j = add(j, a);
            if n & 1 == 0 { n = far(n) - 1; v[(n % 3) as usize] = f; }
            // A part of one.
            unsafe { *(&raw mut c).cast::<u8>().add((n % 16) as usize) ^= n as u8; }
            n -= 1;
        }
        let mut s = add(add(add(a, b), add(c, d)), add(add(e, f), add(g, h)));
        for x in v { s = add(s, x); }
        bytes(add(s, add(i, j)))
    }
    // One that keeps its value from round to round, but is there only at times.
    #[inline(never)]
    fn at_times(m: &[u8; 16], n: u32) -> [u8; 16] {
        let mut kept: Option<V> = None;
        let mut s = load(m);
        for i in 0..n {
            if let Some(k) = kept { s = add(s, k); }
            kept = if far(i) % 3 == 0 { Some(add(s, s)) } else if i % 5 == 0 { None } else { kept };
        }
        bytes(s)
    }
    let m = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 200];
    for n in [0, 1, 2, 7, 30] { println!("{:?}\n{:?}", many(&m, n), at_times(&m, n)); }
    let h: Vec<u8> = (0..1000u32).map(|i| (i * i % 7) as u8).collect();
    println!("{} {} {}", sum(&h, 0), sum(&h, 2), sum(&h, 3));
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn run() {}
fn main() { run() }
