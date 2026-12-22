extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! tab { ($($n:ident = $v:expr),*) => { $(const $n: i32 = $v;)* const ALL: [i32; 0 $(+ { let _ = $n; 1 })*] = [$($n),*]; } }
tab!(A = 1, B = A + 1, C = B * 2);
macro_rules! mac { ($n:ident = $v:expr) => { const $n: i32 = $v; } }
struct T; impl T { mac!{ X = 4 } }
fn main() { out(ALL[2]); out(T::X); }
