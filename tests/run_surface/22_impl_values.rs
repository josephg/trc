// Values of all forms behind `impl Trait`, and a fn that calls itself.
trait G { fn g(&self) -> u64; }
#[derive(Clone, Copy)] struct Big([u64; 5]);
impl G for Big { fn g(&self) -> u64 { self.0[4] } }
impl G for u8 { fn g(&self) -> u64 { *self as u64 } }
impl G for f32 { fn g(&self) -> u64 { *self as u64 } }
impl G for i128 { fn g(&self) -> u64 { (*self >> 64) as u64 } }
impl G for &str { fn g(&self) -> u64 { self.len() as u64 } }
impl G for (u32, u64) { fn g(&self) -> u64 { self.0 as u64 + self.1 } }
impl<T: G, const N: usize> G for [T; N] { fn g(&self) -> u64 { let mut s = N as u64 * 100; for x in self { s += x.g(); } s } }
fn a(n: u32) -> impl G { if n > 0 { return a(n - 1); } 5u8 }
fn b(n: u32) -> impl G { if n > 0 { return b(n - 1); } Big([1, 2, 3, 4, 9]) }
fn c(n: u32) -> impl G { if n > 0 { return c(n - 1); } (3u32, 4u64) }
fn d(n: u32) -> impl G { if n > 0 { let x = d(n - 1); assert!(x.g() == 9); return x; } Big([1, 2, 3, 4, 9]) }
fn e(n: u32) -> (impl G, u8) { if n > 0 { let x = e(n - 1); return x; } (7u8, n as u8) }
fn float() -> impl G + Copy { 2.5f32 }
fn double() -> impl Into<f64> { 1.5 }
fn wide() -> impl G + Copy { 7i128 << 64 }
fn small() -> impl Into<i128> { 1i128 << 100 }
fn text() -> impl G { "four" }
fn array<const N: usize>(x: impl G + Copy) -> impl G { [x; N] }
fn same<T: G>(t: T) -> impl G { [t] }
fn itself() -> impl Sized { itself() }
impl G for bool { fn g(&self) -> u64 { let f = |n: u64| -> u64 { n + *self as u64 }; f(1) } }
fn main() {
    assert!(a(3).g() == 5 && b(3).g() == 9 && c(3).g() == 7 && d(3).g() == 9 && e(2).0.g() == 7);
    let (x, y) = (float(), wide());
    assert!(x.g() + y.g() == 9 && double().into() == 1.5 && small().into() == 1i128 << 100 && text().g() == 4);
    assert!(array::<3>(2u8).g() == 306 && array::<2>(wide()).g() == 214 && same(array::<1>(true)).g() == 202);
    let l = [float(), float()];
    assert!(l.g() == 204);
    if x.g() == 0 { itself(); }
}
