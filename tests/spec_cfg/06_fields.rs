// Fields of structs, tuple structs and of variants; also the first, the last, all, and types full of commas and angles.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
struct A { #[cfg(off)] a: Map<K, Vec<(u8, u8)>>, b: i64, #[cfg(off)] c: fn(u8, u8) -> [u8; { 1 + 2 }], #[cfg(on)] d: i64, #[cfg(not(on))] pub(crate) d: i64, #[cfg(off)] e: u8 }
struct T(#[cfg(off)] Map<K, V<K, K>>, pub i64, #[cfg(off)] (u8, u8), i64, #[cfg(off)] u8);
struct N { #[cfg(off)] x: i64 }
struct NT(#[cfg(off)] i64);
#[derive(Clone, Copy)] struct G<X> { #[cfg(off)] a: Missing<X>, #[cfg(not(off))] a: X, #[allow(dead_code)] #[cfg(off)] #[doc = "x"] z: u8 }
enum E { V(#[cfg(off)] u8, i64, #[cfg(not(off))] i64), W { #[cfg(off)] a: u8, b: i64 } }
fn main() {
    let a = A { b: 1, d: 2 }; p(a.b); p(a.d); let t = T(3, 4); p(t.0 * t.1); let T(x, y) = t; p(x + y);
    let _n = N {}; let _m = NT(); p(core::mem::size_of::<N>() as i64 + core::mem::size_of::<NT>() as i64);
    let g = G { a: 5 }; let h = g; p(g.a + h.a);
    p(match E::V(6, 7) { E::V(a, b) => a * b, E::W { b } => b }); p(match (E::W { b: 8 }) { E::V(..) => 0, E::W { b } => b });
}
