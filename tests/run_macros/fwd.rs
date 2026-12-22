extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! a { ($e:expr) => { b!(x $e) } }
macro_rules! b { (x $e:expr) => { c!($e, $e) } }
macro_rules! c { ($a:expr, $($b:tt)*) => { $a * d!($($b)*) } }
macro_rules! d { ($($t:tt)*) => { $($t)* - 1 } }
macro_rules! it { ($($i:item)*) => { it2!($($i)*); } }
macro_rules! it2 { ($($i:item)*) => { $($i)* } }
it!(fn f() -> i32 { 3 } struct S(i32); impl S { fn g(&self) -> i32 { self.0 } });
macro_rules! tys { ($t:ty) => { tys2!($t, Vec2<$t>) } }
macro_rules! tys2 { ($a:ty, $b:ty) => { { let x: $b = Vec2(3 as $a, 4 as $a); x.0 as i32 + x.1 as i32 } } }
struct Vec2<T>(T, T);
macro_rules! st { ($s:stmt) => { st2!($s); } } macro_rules! st2 { ($s:stmt) => { $s; } }
macro_rules! pa { ($p:pat, $e:expr) => { pa2!($p, $e) } } macro_rules! pa2 { ($p:pat, $e:expr) => { match $e { $p => 1, _ => 0 } } }
macro_rules! bl { ($b:block) => { bl2!($b) } } macro_rules! bl2 { ($b:block) => { if true $b else $b } }
macro_rules! def { ($($t:tt)*) => { macro_rules! made { () => { $($t)* }; } } }
def!(1 + 2);
macro_rules! def2 { ($e:expr) => { macro_rules! made2 { () => { $e }; ($x:expr) => { $x * $e }; } } }
def2!(1 + 2);
fn main() { out(a!(1 + 2)); out(f() + S(4).g()); out(tys!(u8)); st!(let q = 5); out(q); out(pa!(1 | 2, 2)); out(bl!({ 1 + 1 })); out(made!() * 2); out(made2!() * 2); out(made2!(2 + 1)); }
