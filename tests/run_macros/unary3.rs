extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! asg2 { ($p:expr, $v:expr) => { $p = $v; } }
macro_rules! r { ($e:expr) => { *$e } }
struct S { a: i32, b: [i32; 3] }
macro_rules! nw { ($n:ident { $($f:ident: $e:expr),* $(,)? }) => { $n { $($f: $e),* } }; ($n:ident $($f:ident)*) => { $n { $($f),* } } }
macro_rules! dst { ($n:ident, $e:expr; $($f:ident)*) => { let $n { $($f),* } = $e; } }
fn main() { let z; asg2!(z, 3); out(z); let mut s = nw!(S { a: 1, b: [1; 3], }); let a = 4; let b = [1, 2, 3]; let q = nw!(S a b); s.b[r!(&1)] = q.a; out(s.b[1] + s.a); let mut k = 0; asg2!(k, k + 1); out(k); dst!(S, s; a b); out(a + b[1]); }
