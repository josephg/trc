extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! t { ($t:ty) => { $t } } macro_rules! pr { ($a:ty, $b:ty) => { (W<$a>, $b) } }
struct W<T>(T); macro_rules! fnd { ($n:ident -> $r:ty) => { fn $n() -> $r { W(W(3)) } } } fnd!(ff -> W<W<i32>>);
macro_rules! tt { ($n:ident : $($t:tt)*) => { let $n: $($t)*; } }
macro_rules! im { ($t:ident<$a:ty>) => { impl M for $t<$a> { fn m(&self) -> i32 { 7 } } } } trait M { fn m(&self) -> i32; } im!(W<W<u8>>);
fn main() { let x: t!(W<W<i32>>) = ff(); out(x.0.0); let y: pr!(W<i32>, i32) = (W(W(1)), 2); out(y.0.0.0); tt!(z: W<W<i32>>); z = W(W(9)); out(z.0.0); out(W(W(1u8)).m()); }
