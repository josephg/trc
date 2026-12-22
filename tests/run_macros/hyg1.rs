extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! using_a { ($e:expr) => { { let a = 42; $e } } }
macro_rules! dbl { ($e:expr) => { { let x = $e; x + x } } }
macro_rules! bind { ($n:ident) => { let $n = 5; let hidden = 6; out(hidden); } }
macro_rules! def { ($n:ident) => { fn $n(x: i32) -> i32 { let y = x + 1; y * x } } }
def!(g);
macro_rules! lp { ($e:expr) => { 'a: loop { loop { if $e { break 'a; } } } } }
macro_rules! shadow { ($x:ident) => { let $x = $x + 1; let x = 100; out(x); out($x); } }
macro_rules! inner { ($x:ident) => { let y = $x; dbl2!(y, $x) } }
macro_rules! dbl2 { ($a:ident, $b:ident) => { let q = $a * 10 + $b; out(q); let $a = 77; out($a + $b); } }
fn main() {
    let a = 1; out(using_a!(a * 2)); let x = 3; out(dbl!(x + 1)); bind!(hidden); out(hidden); out(g(4));
    lp!(true); shadow!(x); out(x); let mut n = 0; 'a: loop { n += 1; lp!(n > 0); if n > 3 { break 'a; } } out(n);
    inner!(x);
    let y = 1; inner!(y); out(y);
}
