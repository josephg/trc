//! Generic code full of traits: numbers modulo a prime with operators, polynomials over any ring, powers.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 12000000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}
use core::ops::{Add, Mul, Sub};

trait Ring: Copy + Add<Output = Self> + Mul<Output = Self> + Sub<Output = Self> + PartialEq { const ZERO: Self; const ONE: Self; fn from(n: u64) -> Self; fn bits(self) -> u64; }
trait Prime: Copy + PartialEq { const P: u64; }
#[derive(Clone, Copy, PartialEq)] struct A;
#[derive(Clone, Copy, PartialEq)] struct B;
impl Prime for A { const P: u64 = 998244353; }
impl Prime for B { const P: u64 = 1000000007; }
#[derive(Clone, Copy, PartialEq)]
struct Mod<M> { v: u32, m: core::marker::PhantomData<M> }
fn md<M: Prime>(v: u64) -> Mod<M> { Mod { v: v as u32, m: core::marker::PhantomData } }
impl<M: Prime> Add for Mod<M> { type Output = Self; fn add(self, o: Self) -> Self { let s = self.v as u64 + o.v as u64; md(if s >= M::P { s - M::P } else { s }) } }
impl<M: Prime> Sub for Mod<M> { type Output = Self; fn sub(self, o: Self) -> Self { md(if self.v >= o.v { self.v as u64 - o.v as u64 } else { self.v as u64 + M::P - o.v as u64 }) } }
impl<M: Prime> Mul for Mod<M> { type Output = Self; fn mul(self, o: Self) -> Self { md(self.v as u64 * o.v as u64 % M::P) } }
impl<M: Prime> Ring for Mod<M> { const ZERO: Self = Mod { v: 0, m: core::marker::PhantomData }; const ONE: Self = Mod { v: 1, m: core::marker::PhantomData }; fn from(n: u64) -> Self { md(n % M::P) } fn bits(self) -> u64 { self.v as u64 } }
#[derive(Clone, Copy, PartialEq)]
struct Complex<R> { re: R, im: R }
impl<R: Ring> Add for Complex<R> { type Output = Self; fn add(self, o: Self) -> Self { Complex { re: self.re + o.re, im: self.im + o.im } } }
impl<R: Ring> Sub for Complex<R> { type Output = Self; fn sub(self, o: Self) -> Self { Complex { re: self.re - o.re, im: self.im - o.im } } }
impl<R: Ring> Mul for Complex<R> { type Output = Self; fn mul(self, o: Self) -> Self { Complex { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re } } }
impl<R: Ring> Ring for Complex<R> { const ZERO: Self = Complex { re: R::ZERO, im: R::ZERO }; const ONE: Self = Complex { re: R::ONE, im: R::ZERO }; fn from(n: u64) -> Self { Complex { re: R::from(n), im: R::from(n >> 7) } } fn bits(self) -> u64 { self.re.bits() ^ self.im.bits() << 20 } }
fn pow<R: Ring>(mut b: R, mut e: u64) -> R { let mut r = R::ONE; while e > 0 { if e & 1 == 1 { r = r * b; } b = b * b; e >>= 1; } r }
fn eval<R: Ring>(c: &[R; 8], x: R) -> R { let mut s = R::ZERO; for k in c.iter() { s = s * x + *k; } s }
fn run<R: Ring>(n: usize) -> u64 {
    let mut c = [R::ZERO; 8];
    for i in 0..8 { c[i] = R::from(i as u64 * 7919 + 1); }
    let (mut x, mut h) = (R::from(3), 0u64);
    for i in 0..n / 10 { x = eval(&c, x) + R::ONE; h = h.wrapping_mul(31).wrapping_add(x.bits()); if i % 16 == 0 { x = x + pow(x, i as u64); } }
    h
}
fn main() { let n = size(); show(run::<Mod<A>>(n)); show(run::<Mod<B>>(n)); show(run::<Complex<Mod<A>>>(n / 2)); }
