extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
fn f(x: i32) -> i32 { match x { 1 => 1, 2 => unreachable!("no {}", x), 3 => todo!(), _ => unimplemented!("a") } }
fn main() { out(f(1)); out(f(3)); }
