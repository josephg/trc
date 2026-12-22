extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
crate::mk!(p1, 4);
mod k { crate::mk! { p2, 5 } pub fn t() -> i32 { p2() } }
use mk as mm;
mm!(p3, 6);
struct S;
impl S { crate::mk!(p4, 7); }
mod d { #[macro_export] macro_rules! mk { ($n:ident, $e:expr) => { pub fn $n() -> i32 { $e } } } }
fn main() { out(p1()); out(k::t()); out(p3()); out(S::p4()); }
