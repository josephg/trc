extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! st { ($(#[$a:meta])* $v:vis struct $n:ident { $($(#[$b:meta])* $w:vis $f:ident: $t:ty),* $(,)? }) => { $(#[$a])* $v struct $n { $($(#[$b])* $w $f: $t),* } } }
st! { #[derive(Clone, Copy)] #[allow(dead_code)] pub struct Q { #[allow(dead_code)] pub a: i32, b: u8, pub(crate) c: (i32, i32), } }
macro_rules! at { ($a:meta, $i:item) => { #[$a] $i } }
at!(inline, fn f() -> i32 { 4 }); at!(derive(Clone), struct R(i32););
fn main() { let q = Q { a: 1, b: 2, c: (3, 4) }; let r = q; out(q.a + r.b as i32 + q.c.1); out(f()); out(R(3).clone().0); }
