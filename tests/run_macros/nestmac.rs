extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! make { ($name:ident, $val:expr) => { macro_rules! $name { ($x:ident) => { let a = $val; let $x = a + 1; }; } } }
macro_rules! two { ($n:ident) => { make!($n, 7); fn helper() -> i32 { $n!(z); z } } }
two!(mm);
macro_rules! deep { ($a:ident) => { { let a = 1; macro_rules! d1 { ($b:ident) => { { let a2 = a * 10; macro_rules! d2 { () => { a + a2 + $a + $b } } let a = 1000; let a2 = 5; d2!() + a + a2 } } } let a = 100; d1!(a) + a } } }
fn main() { out(helper()); mm!(q); out(q); let a = 5; mm!(a); out(a); out(deep!(a)); let x = 1; out(deep!(x)); }
