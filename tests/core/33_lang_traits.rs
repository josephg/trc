// Clone, Copy, Drop, Sized and the Fn traits are declared in core, by paths, with provided methods.
use std::clone::Clone as C2; use std::ops::{Drop, Fn as F, FnOnce};
use std::marker::Sized as Z;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
struct A(u8); impl Clone for A { fn clone(&self) -> A { p(b'c'); A(self.0) } }
struct B(u8); impl Clone for B { fn clone(&self) -> B { p(b'C'); B(self.0) } fn clone_from(&mut self, s: &B) { p(b'F'); self.0 = s.0; } }
struct D(u8); impl Drop for D { fn drop(&mut self) { p(b'd'); p(self.0); } }
#[derive(Clone)] struct G<T>(T, u8);
fn cf<T: Clone>(a: &mut T, b: &T) { a.clone_from(b); T::clone_from(a, b); }
fn co<T: C2 + Copy>(t: &T) -> T { *t }
fn g<T: F(u8) -> u8 + Z>(t: T) -> u8 { t(1) }
fn h<T: core::ops::FnOnce() -> u8>(t: T) -> u8 { t() }
trait Q: std::marker::Sized { fn q(self) -> Self { self } }
impl Q for u8 {}
fn main() {
    let x = b'0'; p(g(|a| a + x) + h(|| 2u8.q()));
    let mut a = A(b'1'); a.clone_from(&A(b'2')); p(a.0); cf(&mut a, &A(b'3')); p(a.0);
    let mut b = B(b'1'); b.clone_from(&B(b'2')); p(b.0); cf(&mut b, &B(b'4')); p(b.0);
    let mut n = b'5'; n.clone_from(&b'6'); p(n); cf(&mut n, &b'7'); p(n); p(co(&n));
    let mut g = G(A(b'8'), 1); g.clone_from(&G(A(b'9'), 2)); p(g.0.0); let mut t = (B(b'x'), 1u8); t.clone_from(&(B(b'y'), 2)); p(t.0.0);
    let f = A::clone; p(f(&a).0); let h: fn(&u8) -> u8 = Clone::clone; p(h(&b'z')); let _d = D(b'q'); { let _e = D(b'r'); } p(b'\n');
}
