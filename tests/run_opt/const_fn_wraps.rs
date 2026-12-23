// flags: -C overflow-checks=off
// A const fn that a constant calls has the checks of its crate, so here none; the body of the constant has them always (tests/reject_core/310 to 312).
#![allow(warnings)]
const fn add(x: u8) -> u8 { x + 100 } const fn all(mut x: i32, s: u32) -> [i32; 5] { let y = x << s; let n = -x; x -= 1; x *= 3; [x, y, n, x + n, i32::MAX - n] }
const fn wide(x: u128, s: u32) -> (u128, u128, i128) { (x + 1, x << s, -(i128::MIN + (x - x) as i128)) } const fn gen<const N: usize>(x: usize) -> usize { x * N }
const fn deep(n: u32) -> u32 { if n == 0 { 1 } else { deep(n - 1) * 1000 } } const fn sum(a: &[u8]) -> u8 { let (mut i, mut s) = (0, 0); while i < a.len() { s += a[i]; i += 1; } s }
struct S(u8); impl S { const fn at(&self, o: u8) -> u8 { self.0 + o } const Q: u8 = S(200).at(100); } struct C<const N: u8>; impl<const N: u8> C<N> { const D: u8 = add(N); fn n(&self) -> u8 { N } }
const A: u8 = add(200); static B: u8 = add(201); #[repr(u8)] enum E { X = add(202) }
const L: [i32; 5] = all(i32::MIN, 33); const W: (u128, u128, i128) = wide(!0, 129); const R: [u8; 2] = { let (mut i, mut r) = (0, [0; 2]); while i < 2 { r[i] = add(200 + i as u8); i += 1; } r };
fn main() {
    println!("{A} {B} {} {} {:?} {:?} {:?}", E::X as u8, S::Q, L, W, R);
    println!("{} {} {} {}", [0u8; add(200) as usize].len(), const { add(210) }, C::<{ add(220) }>.n(), C::<250>::D);
    println!("{} {} {}", const { gen::<3>(usize::MAX) }, const { deep(9) }, const { sum(&[200, 100, 50]) });
}
