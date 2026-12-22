extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! acc { ($t:ident: $($f:ident $ty:ty),*) => { impl $t { $(fn $f(&self) -> $ty { self.$f })* } } }
struct P { a: i32, b: u8 }
acc!(P: a i32, b u8);
macro_rules! ms { ($($n:ident $v:expr;)*) => { $(fn $n(&self) -> i32 { $v + self.a })* }; }
impl P { ms!(m1 1; m2 2;); ms! { m3 3 * 2; } const C: i32 = 5; }
macro_rules! sig { ($n:ident) => { fn $n(&self) -> i32; }; ($n:ident => $v:expr) => { fn $n(&self) -> i32 { $v } } }
trait T { sig!(one); sig!(two => 2); fn z(&self) -> i32 { self.one() + self.two() } }
impl T for i32 { fn one(&self) -> i32 { *self } }
fn main() { out(5.z()); let p = P { a: 2, b: 3 }; out(p.a() + p.b() as i32 + p.m1() + p.m2() + p.m3() + P::C); }
