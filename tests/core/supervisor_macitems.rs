use std::{mem, slice};
extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
macro_rules! ops { ($($n:ident = $e:expr),* $(,)?) => { $(fn $n(x: i64) -> i64 { let f = |x: i64| -> i64 { $e(x) }; f(x) })* const COUNT: usize = [$(stringify!($n)),*].len(); } }
macro_rules! shape { ($name:ident { $($f:ident : $t:ty = $d:expr),* } $(impl $tr:ident)?) => { #[derive(Clone, Copy, PartialEq)] struct $name { $($f: $t),* } impl $name { fn new() -> Self { $name { $($f: $d),* } } fn sum(&self) -> i64 { 0 $(+ self.$f as i64)* } } $(impl $tr for $name { fn go(&self) -> i64 { self.sum() * 2 } })? } }
macro_rules! en { ($n:ident: $($v:ident),*) => { #[derive(Clone, Copy)] enum $n { $($v),* } impl $n { const ALL: &'static [$n] = &[$($n::$v),*]; fn idx(self) -> usize { self as usize } } } }
macro_rules! with { ($x:ident, $b:block) => {{ fn helper(v: i64) -> i64 { v + 1000 } let $x = helper(1); $b }} }
macro_rules! nest { ($n:ident) => { macro_rules! inner { ($e:expr) => { $e * 2 } } fn $n(x: i64) -> i64 { inner!(x + 1) } } }
trait Go { fn go(&self) -> i64; fn def(&self) -> i64 { self.go() + 1 } }
fn main() {
    ops! { dbl = |x| x * 2, inc = |x: i64| x + 1, sq = |y: i64| y * y } out(sq(inc(dbl(3)))); out(COUNT as i64);
    { fn dbl(x: i64) -> i64 { x * 200 } out(dbl(1)); } out(dbl(1));
    shape! { P { a: u8 = 5, b: i32 = -2 } impl Go } let p = P::new(); out(p.sum()); out(p.def()); out((p == P { a: 5, ..p }) as i64);
    en!(Col: Red, Green, Blue); for c in Col::ALL.iter() { out(c.idx() as i64); } let extra = 7; out(with!(y, { y + extra })); nest!(tw); out(tw(4));
    let r = { macro_rules! loc { () => { struct L(i64); impl Drop for L { fn drop(&mut self) { pc(b'~'); } } } } loc!(); let l = L(8); l.0 }; out(r);
    let a = [1u16, 2, 3]; out(mem::size_of_val(&a) as i64 + mem::size_of_val("hey") as i64 * 10 + mem::align_of_val(&a[..]) as i64 * 100); let b = unsafe { slice::from_raw_parts(a.as_ptr() as *const u8, 6) }; out(b[2] as i64); out(slice::from_ref(&9i64)[0]); pc(b'\n');
}
