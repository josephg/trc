extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
fn ap<F: FnOnce(i32) -> i32>(f: F) -> i32 { f(3) } fn ap2<T, F: Fn(T) -> T>(x: T, f: F) -> T { f(x) }
macro_rules! cl { ($p:ident => $b:expr) => { |$p| $b } }
macro_rules! mv { ($v:ident, $b:expr) => { { let $v = $v; move || $b } } }
fn main() { let k = 10; out(ap(cl!(x => x + k))); out(ap2(4, cl!(x => x * 2))); let f = mv!(k, k + 1); out(f()); let mut n = 0; let mut g = || { macro_rules! bump { () => { n += 2 } } bump!(); bump!(); }; g(); g(); out(n); out(ap2(1u8, cl!(x => x + 1)) as i32); }
