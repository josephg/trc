extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! t { ($t:ty) => { ($t, i32) } }
macro_rules! al { () => { i32 } }
struct Box2<T> { x: T }
fn main() { let b: Box2<t!(u8)> = Box2 { x: (1, 2) }; out(b.x.1); out(<al!()>::MAX - 5); let s = core::mem::size_of::<t!(u8)>(); out(s as i32); let c = |x: al!()| -> al!() { x + 1 }; out(c(1)); out(300 as al!() + 1); let p: fn(al!()) -> al!() = |x| x; out(p(3)); }
