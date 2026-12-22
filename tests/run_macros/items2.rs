extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! sig { ($n:ident) => { fn $n(&self) -> i32; }; ($n:ident => $v:expr) => { fn $n(&self) -> i32 { $v } } }
trait T { sig!(one); sig!(two => 2); fn z(&self) -> i32 { self.one() + self.two() } }
macro_rules! imp { ($($t:ty => $v:expr),* $(,)?) => { $(impl T for $t { fn one(&self) -> i32 { $v } })* } }
imp!(i32 => 1, u8 => 2 + 3, (i32, u8) => 7,);
macro_rules! en { ($n:ident { $($v:ident = $d:expr),* }) => { #[derive(Clone, Copy)] enum $n { $($v = $d),* } impl $n { fn all(i: i32) -> $n { match i { $(x if x == $d => $n::$v,)* _ => $n::first() } } fn first() -> $n { en!(@first $n $($v)*) } } }; (@first $n:ident $v:ident $($r:ident)*) => { $n::$v } }
en!(E { A = 1, B = 5, C = 5 + 2 });
macro_rules! gen { ($n:ident<$($g:ident),*>) => { struct $n<$($g),*> { $($g: $g),* } } }
#[allow(non_snake_case)] mod w { }
gen!(G<X, Y>);
macro_rules! stat { ($($n:ident: $t:ty = $e:expr;)*) => { $(static $n: $t = $e;)* } }
stat! { S1: i32 = 4 + 4; S2: [i32; 2] = [1, 2]; }
macro_rules! nest { ($m:ident { $($t:tt)* }) => { pub mod $m { $($t)* } } }
nest!(inner { pub fn f() -> i32 { 3 } nest!(deep { pub fn g() -> i32 { super::f() + 1 } }); });
macro_rules! dm { ($n:ident, $v:expr) => { macro_rules! $n { () => { $v }; ($e:expr) => { $e + $v }; } } }
dm!(five, 5);
dm! { six, 5 + 1 }
macro_rules! al { () => { i32 } }
type A = al!();
fn main() {
    out(1.z()); out(2u8.one()); out((1, 2u8).z()); out(E::all(7) as i32); out(E::all(2) as i32);
    let g = G { X: 3, Y: 4u8 }; out(g.X + g.Y as i32); out(S1 + S2[1]); out(inner::f() + inner::deep::g()); out(five!()); out(five!(2)); out(six!() * 2);
}
