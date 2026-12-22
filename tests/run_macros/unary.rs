extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! asg2 { ($p:expr, $v:expr) => { $p = $v; } }
macro_rules! m { ($e:expr) => { ($e, -$e, !$e, $e as i64 as i32) } }
macro_rules! r { ($e:expr) => { *$e } }
macro_rules! f { ($f:expr, $($a:expr),*) => { $f($($a),*) } }
macro_rules! fld { ($e:expr, $f:ident) => { $e.$f } }
macro_rules! asg { ($p:expr, $v:expr) => { $p = $v; $p += $v; } }
struct S { a: i32, b: [i32; 3] }
fn id(x: i32, y: i32) -> i32 { x - y }
fn main() { let t = m!(3 + 4); out(t.0 + t.1 + t.2 + t.3); let x = 5; let mut y = 6; out(r!(&x)); *r!(&mut &mut y) = 8; out(y); out(f!(id, 3, 2)); out(f!(|a: i32, b: i32| a * b, 3, 2));
  let mut s = S { a: 1, b: [1, 2, 3] }; asg!(s.a, 4); asg!(s.b[1], 7); out(fld!(s, a)); out(fld!(S { a: 3, b: [0; 3] }, b)[0]); out(s.b[1]); let p = &mut s; asg!(p.a, 2); asg!(r!(p).b[0], 2); out(p.a + p.b[0]); let z; asg2!(z, 3); out(z); out(&s.a as *const i32 as usize as i32 & 0); }
