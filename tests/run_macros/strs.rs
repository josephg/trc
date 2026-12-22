extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! s { ($($t:tt)*) => { stringify!($($t)*) } }
macro_rules! se { ($e:expr) => { stringify!($e) } }
macro_rules! si { ($e:ident) => { stringify!(a $e b, $e) } }
macro_rules! st { ($e:ty) => { stringify!(x: $e;) } }
macro_rules! w { () => { stringify!(fn f(a: i32) -> i32 { a+1 }) } }
fn main() { strs(s!(a+b)); strs(s!(a + b , c)); strs(se!(a+b * (c - 1))); strs(si!(foo)); strs(st!(Vec<i32>)); strs(w!()); strs(stringify!()); strs(stringify!(#[a] fn f<'a>(x: &'a str) -> Result<i32, ()> { x . y ; -1 .. 2 })); strs(stringify!(a!b != c, $x $ y ? ~)); strs(stringify!('\n' b'x' "a\\b" 007 1_0u8 r)); strs(stringify!({a} { b } {} [ ] ( x ) x (y) if (z) pub (crate) Self (1) a::b :: c)); strs(concat!()); strs(concat!("a\\", '\n', stringify!(x y), 0x10, 1_000u32, false,)); strs(concat!(concat!("p", 1), 2)); }
