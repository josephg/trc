extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! ret2 { ($v:expr) => { $v } }
macro_rules! tr { ($e:expr) => { match $e { R::Ok(v) => v, R::Err(e) => return R::Err(e) } } }
enum R { Ok(i32), Err(i32) }
fn a(x: i32) -> R { if x > 2 { R::Err(x) } else { R::Ok(x) } }
fn b(x: i32) -> R { let y = tr!(a(x)) + tr!(a(x + 1)); R::Ok(y) }
macro_rules! until { ($c:expr, $b:block) => { loop { if $c { break; } $b } } }
macro_rules! ret { ($v:expr) => { return $v } }
fn c(x: i32) -> i32 { if x == 1 { ret!(5); } until!(x > 0, { ret!(6) }); 7 }
fn main() { let mut x = 0; while x < 4 { match b(x) { R::Ok(v) => out(v), R::Err(v) => out(-v) } x += 1; } out(c(1) + c(0) * 10 + c(2) * 100); let mut i = 0; until!(i == 3, { i += 1; if i == 2 { continue; } out(i); }); out(loop { break ret2!(4); }); }
