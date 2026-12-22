extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! p { ($a:ident) => { Some2::S($a) }; () => { 1 | 2 } }
macro_rules! t { ($t:ty) => { ($t, i32) } }
macro_rules! pp { ($p:pat => $e:expr, $v:expr) => { match $v { $p => $e, _ => -1 } } }
macro_rules! ppr { ($p:pat => $e:expr, $v:expr) => { match &$v { &$p => $e, _ => -1 } } }
macro_rules! arr { ($t:ty; $n:expr) => { [$t; $n * 2] } }
macro_rules! rng { ($a:literal, $b:expr) => { $a..=$b } }
enum Some2 { S(i32), N }
fn f(x: t!(u8), y: &arr!(i32; 1 + 1)) -> t!(i32) { (x.0 as i32, x.1 + y[3]) }
fn main() {
    let v = Some2::S(4); match v { p!(q) => out(q), _ => {} } match Some2::N { p!(q) => out(q), Some2::N => out(8) }
    match 2 { p!() => out(1), _ => out(0) } match (1, 2) { (p!(), p!()) => out(5), _ => out(6) }
    out(pp!(1 | 2 => 10, 2)); out(ppr!(1 | 2 => 11, 2)); let r = f((1, 2), &[1, 2, 3, 4]); out(r.0 + r.1);
    match 5 { rng!(1, 5) => out(1), _ => out(2) } match -3 { rng!(-4, -2) => out(1), _ => out(2) }
    let b: Box2<t!(u8)> = Box2 { x: (1, 2) }; out(b.x.1); 
}
struct Box2<T> { x: T }
