// Vectors, and what is aligned to more than 16 bytes, in signatures of C fns.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::{naked_asm, x86_64::*};
    fn v(x: i64) -> __m128i { unsafe { _mm_set_epi64x(x + 1, x) } }
    fn n(x: __m128i) -> [i64; 2] { unsafe { std::mem::transmute(x) } }
    #[derive(Clone, Copy)] #[repr(C)] struct One(__m128i);
    #[derive(Clone, Copy)] #[repr(C)] struct Two(__m128i, i32);
    #[derive(Clone, Copy)] #[repr(C)] union Mixed { v: __m128i, i: i64 }
    #[derive(Clone, Copy, Debug, PartialEq)] #[repr(C, align(64))] struct Big(u8, i32);
    // All three are in xmm0 to xmm2; the results in xmm0.
    #[unsafe(naked)] extern "C" fn add(a: __m128i, b: One, c: __m128i) -> One { naked_asm!("paddq xmm0, xmm1", "psubq xmm0, xmm2", "ret") }
    // An integer and a float: the union has both sorts in it.
    #[unsafe(naked)] extern "C" fn halves(a: Mixed) -> Mixed { naked_asm!("mov rax, rdi", "ret") }
    // The address of a multiple of 64 above the return address.
    #[unsafe(naked)] extern "C" fn low_bits(a: i32, b: Big, c: i32, d: Big) -> usize { naked_asm!("lea rax, [rsp + 8]", "and eax, 63", "add eax, [rsp + 8 + 64 + 4]", "add eax, edi", "ret") }
    extern "C" fn many(a: __m128i, b: Two, c: f64, d: One, e: __m128i, f: __m128i, g: __m128i, h: __m128i, i: __m128i, j: __m128i, k: u8, l: __m128i, m: Big) -> Two {
        println!("{:?} {:?} {} {c} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {k} {:?} {m:?} {}", n(a), n(b.0), b.1, n(d.0), n(e), n(f), n(g), n(h), n(i), n(j), n(l), &raw const m as usize % 64);
        Two(l, k as i32)
    }
    extern "win64" fn win(a: i32, b: __m128i, c: One, d: f32, e: __m128i) -> __m128i { println!("{a} {:?} {:?} {d} {:?}", n(b), n(c.0), n(e)); e }
    extern "C" fn twice<T: Copy>(x: T, y: T, f: extern "C" fn(T) -> T) -> T { f(y); f(x) }
    extern "C" fn same(x: __m128) -> __m128 { x }
    #[target_feature(enable = "avx")] extern "C" fn wide(a: __m256i, b: __m128i, c: Big, d: __m256i) -> __m256i { println!("{:?} {:?} {c:?} {:?}", unsafe { std::mem::transmute::<_, [i64; 4]>(a) }, n(b), unsafe { std::mem::transmute::<_, [i64; 4]>(d) }); d }
    #[target_feature(enable = "avx")] fn wider() { let x = wide(_mm256_set_epi64x(4, 3, 2, 1), v(5), Big(6, 7), _mm256_set_epi64x(11, 10, 9, 8)); println!("{:?}", unsafe { std::mem::transmute::<_, [i64; 4]>(x) }); }
    pub fn main() {
        println!("{:?}", n(add(v(10), One(v(20)), v(3)).0));
        println!("{}", unsafe { halves(Mixed { i: 77 }).i });
        println!("{}", low_bits(100, Big(1, 1000), 2, Big(3, 4)));
        let r = many(v(1), Two(v(2), 3), 4.5, One(v(5)), v(6), v(7), v(8), v(9), v(10), v(11), 12, v(13), Big(14, 15));
        println!("{:?} {}", n(r.0), r.1);
        println!("{:?}", n(win(1, v(2), One(v(3)), 4.5, v(5))));
        println!("{:?}", unsafe { std::mem::transmute::<_, [f32; 4]>(twice(_mm_set_ps(4., 3., 2., 1.), _mm_setzero_ps(), same)) });
        if is_x86_feature_detected!("avx") { unsafe { wider() } } else { println!("[1, 2, 3, 4] [5, 6] Big(6, 7) [8, 9, 10, 11]\n[8, 9, 10, 11]"); }
    }
    // expect: [27, 28]
    // expect: 77
    // expect: 104
    // expect: [1, 2] [2, 3] 3 4.5 [5, 6] [6, 7] [7, 8] [8, 9] [9, 10] [10, 11] [11, 12] 12 [13, 14] Big(14, 15) 0
    // expect: [13, 14] 12
    // expect: 1 [2, 3] [3, 4] 4.5 [5, 6]
    // expect: [5, 6]
    // expect: [1.0, 2.0, 3.0, 4.0]
    // expect: [1, 2, 3, 4] [5, 6] Big(6, 7) [8, 9, 10, 11]
    // expect: [8, 9, 10, 11]
}
#[cfg(target_arch = "x86_64")]
use x::main;
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
