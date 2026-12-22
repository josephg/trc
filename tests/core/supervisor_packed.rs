extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
use std::mem::{align_of, size_of}; use std::hash::{Hash, Hasher};
#[repr(packed)] #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] struct A<T, const N: usize> { b: u8, t: T, a: [u16; N] }
#[repr(C, packed(2))] #[derive(Clone, Copy, PartialEq, Debug)] struct B { b: u8, q: u64, f: f64, w: u128 }
struct D(i64); impl Drop for D { fn drop(&mut self) { out(self.0); assert!(self as *const D as usize % align_of::<D>() == 0); } }
#[repr(packed)] struct P { x: u8, d: D, e: (D, u8, D), o: Option<D> } #[repr(packed)] struct G<T, const N: usize>(u8, T, [T; N]);
struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0.wrapping_mul(31).wrapping_add(*x as u64); } } }
#[repr(packed)] #[derive(Hash, Clone, Copy)] struct K { a: u8, b: u32, c: i64 }
fn mk(n: i64) -> P { P { x: 1, d: D(n), e: (D(n + 1), 2, D(n + 2)), o: if n % 2 == 0 { Some(D(n + 3)) } else { None } } }
fn main() {
    let a = A { b: 1, t: 7u64, a: [3, 4, 5] }; let c = a.clone(); out((a == c) as i64); out(size_of::<A<u64, 3>>() as i64); let mut e = a; e.t = 6; e.a[1] += 9; out((e < a) as i64); out((a.cmp(&e) as i8) as i64); let t = e.a; out(t[1] as i64); let z: A<i32, 0> = A { b: 0, t: -4, a: [] }; out({ z.t } as i64); pc(b'\n');
    let b = B { b: 1, q: 1 << 40, f: 2.5, w: 1 << 100 }; out(size_of::<B>() as i64); out(align_of::<B>() as i64); out((b == B { f: f64::NAN, ..b }) as i64); out((b == B { b: 1, ..b }) as i64); out(({ b.w } >> 98) as i64); pc(b'\n');
    { let p = mk(10); pc(b'|'); } pc(b'\n'); { let mut p = mk(20); p.d = D(99); pc(b'|'); p.o = None; pc(b'|'); let q = p.d; pc(b'|'); let D(ref v) = q; out(*v); } pc(b'\n');
    { let P { x, d, .. } = mk(31); out(x as i64); pc(b'|'); } pc(b'\n'); { let mut p = mk(40); drop(p.e); pc(b'|'); p.e = (D(7), 0, D(8)); pc(b'|'); } pc(b'\n');
    { let g = G(1, D(1), [D(2), D(3)]); let v = [G(0, D(4), []), G(0, D(5), [])]; pc(b'|'); } pc(b'\n');
    let k = K { a: 1, b: 2, c: -3 }; let mut h = H(7); k.hash(&mut h); let mut h2 = H(7); 1u8.hash(&mut h2); 2u32.hash(&mut h2); (-3i64).hash(&mut h2); out((h.finish() == h2.finish()) as i64); out((cfg!(target_arch = "wasm32") || cfg!(target_feature = "sse2") || cfg!(target_feature = "neon")) as i64);
}
