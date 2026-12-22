extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
trait Sh { fn sh(&self) -> i32; } impl Sh for i32 { fn sh(&self) -> i32 { *self } } impl Sh for u8 { fn sh(&self) -> i32 { *self as i32 + 100 } }
macro_rules! show { ($e:expr) => { { let v = &$e; out(v.sh()); } } }
macro_rules! gfn { ($n:ident<$($t:ident: $b:path),*>) => { fn $n<$($t: $b),*>($($t: $t),*) -> i32 { 0 $(+ $t.sh())* } } }
#[allow(non_snake_case)] gfn!(sum<A: Sh, B: Sh>);
fn g<T: Sh>(x: T, y: i32) -> i32 { macro_rules! tw { ($k:expr) => { x.sh() * $k + y } } show!(x); let y = 1; tw!(2) + y }
macro_rules! wrap { ($n:ident) => { struct $n<T> { v: T } impl<T: Sh> $n<T> { fn get(&self) -> i32 { let v = 1; self.v.sh() + v } fn map<U, F: Fn(&T) -> U>(&self, f: F) -> $n<U> { $n { v: f(&self.v) } } } } }
wrap!(W);
fn main() { out(sum(1, 2u8)); out(g(5u8, 7)); out(g(6, 7)); let w = W { v: 4u8 }; out(w.get()); out(w.map(|x| *x as i32 * 3).get()); let k = 3; let f = |a: i32| { macro_rules! q { () => { a * k } } let a = 100; q!() + a }; out(f(2)); }
