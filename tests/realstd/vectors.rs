// Vectors that go through several fns stay one value; `memmove` of a few bytes, also where they overlap.
use std::ptr;
#[cfg(target_arch = "aarch64")] use std::arch::aarch64::*;
#[cfg(target_arch = "x86_64")] use std::arch::x86_64::*;

#[inline(never)] fn over<const N: usize>(v: &mut [u8], a: usize, b: usize) { unsafe { let p = v.as_mut_ptr(); ptr::copy(p.add(a), p.add(b), N); } }
fn overlaps() {
    let mut v: Vec<u8> = (0..40).collect();
    over::<1>(&mut v, 0, 1); over::<2>(&mut v, 3, 4); over::<4>(&mut v, 5, 7); over::<8>(&mut v, 9, 5); over::<16>(&mut v, 10, 14); over::<16>(&mut v, 20, 13); over::<16>(&mut v, 3, 3); over::<3>(&mut v, 1, 2);
    println!("{v:?}");
    let mut l = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
    unsafe { let p = l.as_mut_ptr(); ptr::copy(p, p.add(4), 16); ptr::copy(p.add(3), p, 8); ptr::copy_nonoverlapping(p.add(10), p, 4); }
    println!("{l:?}");
}
#[cfg(target_arch = "x86_64")] mod v {
    use super::*;
    #[derive(Clone, Copy)] pub struct V(__m128i);
    impl V {
        #[inline] pub fn load(p: &[u8; 16]) -> V { unsafe { V(_mm_loadu_si128(p.as_ptr().cast())) } }
        #[inline] pub fn all(b: u8) -> V { unsafe { V(_mm_set1_epi8(b as i8)) } }
        #[inline] pub fn eq(self, o: V) -> V { unsafe { V(_mm_cmpeq_epi8(self.0, o.0)) } }
        #[inline] pub fn sub(self, o: V) -> V { unsafe { V(_mm_sub_epi8(self.0, o.0)) } }
        #[inline] pub fn out(self) -> [u8; 16] { let mut a = [0; 16]; unsafe { _mm_storeu_si128(a.as_mut_ptr().cast(), self.0); } a }
    }
}
#[cfg(target_arch = "aarch64")] mod v {
    use super::*;
    #[derive(Clone, Copy)] pub struct V(uint8x16_t);
    impl V {
        #[inline] pub fn load(p: &[u8; 16]) -> V { unsafe { V(vld1q_u8(p.as_ptr())) } }
        #[inline] pub fn all(b: u8) -> V { unsafe { V(vdupq_n_u8(b)) } }
        #[inline] pub fn eq(self, o: V) -> V { unsafe { V(vceqq_u8(self.0, o.0)) } }
        #[inline] pub fn sub(self, o: V) -> V { unsafe { V(vsubq_u8(self.0, o.0)) } }
        #[inline] pub fn out(self) -> [u8; 16] { let mut a = [0; 16]; unsafe { vst1q_u8(a.as_mut_ptr(), self.0); } a }
    }
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))] mod v {
    #[derive(Clone, Copy)] pub struct V([u8; 16]);
    impl V {
        pub fn load(p: &[u8; 16]) -> V { V(*p) }
        pub fn all(b: u8) -> V { V([b; 16]) }
        pub fn eq(self, o: V) -> V { let mut a = [0; 16]; for i in 0..16 { a[i] = if self.0[i] == o.0[i] { 255 } else { 0 }; } V(a) }
        pub fn sub(self, o: V) -> V { let mut a = [0; 16]; for i in 0..16 { a[i] = self.0[i].wrapping_sub(o.0[i]); } V(a) }
        pub fn out(self) -> [u8; 16] { self.0 }
    }
}
use v::V;
#[inline] fn same(x: V) -> V { let y = x; let z = y; z }
/// `a` and `b` change places in each round, so a copy must be one.
#[inline(never)] fn swaps(p: &[u8; 16], q: &[u8; 16], n: usize) -> ([u8; 16], [u8; 16]) {
    let (mut a, mut b) = (V::load(p), V::load(q));
    for _ in 0..n { let t = same(a); a = b; b = t.sub(a); }
    (a.out(), b.out())
}
#[inline(never)] fn keeps(p: &mut [u8; 16]) -> [u8; 16] { let old = V::load(p); let w = old; p[0] = 99; let new = V::load(p); w.sub(new).eq(V::all(0)).out() }
#[inline(never)] fn either(c: bool, p: &[u8; 16]) -> [u8; 16] { let mut x = V::all(1); if c { x = V::load(p); } let y = x; x = V::all(3); y.sub(x).out() }
#[inline(never)] fn seven(a: V, b: V) -> V { let c = a.sub(b); let d = c; d.sub(d.eq(c)) }
fn main() {
    overlaps();
    let p: [u8; 16] = std::array::from_fn(|i| i as u8 * 7); let q: [u8; 16] = std::array::from_fn(|i| 200 - i as u8);
    for n in 0..4 { println!("{:?}", swaps(&p, &q, n)); }
    let mut r = p; println!("{:?} {r:?}", keeps(&mut r));
    println!("{:?} {:?}", either(true, &p), either(false, &p));
    println!("{:?}", seven(V::load(&p), V::load(&q)).out());
}
