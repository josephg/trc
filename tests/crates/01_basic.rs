//@ a.rs
extern "C" { fn putchar(c: i32) -> i32; }
pub mod m { pub fn seven() -> i32 { 7 } pub struct P { pub x: i32, y: i32 } impl P { pub fn new(x: i32) -> P { P { x, y: x * 2 } } pub fn sum(&self) -> i32 { self.x + self.y } } }
pub trait Show { fn show(&self); fn twice(&self) { self.show(); self.show(); } }
impl Show for i32 { fn show(&self) { print(*self); } }
pub fn print(x: i32) { let mut d = [0i32; 12]; let mut n = 0; let mut v = x; if v < 0 { unsafe { putchar(45); } v = -v; } loop { d[n] = v % 10; n += 1; v /= 10; if v == 0 { break; } } while n > 0 { n -= 1; unsafe { putchar(48 + d[n]); } } unsafe { putchar(10); } }
pub fn each<T, F: Fn(&T) -> i32>(l: &[T], f: F) -> i32 { let mut s = 0; let mut i = 0; while i < l.len() { s += f(&l[i]); i += 1; } s }
pub static mut COUNT: i32 = 5;
pub static TAB: [i32; 3] = [1, 2, 3];
pub const NAME: &str = "abc";
pub const N: usize = 4;
pub fn bump() -> i32 { unsafe { COUNT += 1; COUNT } }
pub struct D(pub i32);
impl Drop for D { fn drop(&mut self) { print(self.0); } }
#[macro_export] macro_rules! add { ($a:expr, $b:expr) => { $crate::plus($a, $b) } }
pub fn plus(a: i32, b: i32) -> i32 { let f = |x: i32| x + b; f(a) }
#[derive(Clone, Copy)] pub enum E { A, B(i32) }
//@ main.rs: a
use a::{m::P, Show, D};
struct Mine(i32);
impl Show for Mine { fn show(&self) { a::print(self.0 + 100); } }
fn main() {
    a::print(a::m::seven());
    let p = P::new(4); a::print(p.sum());
    5i32.twice(); Mine(1).twice();
    a::print(a::each(&[1, 2, 3], |x| *x * 10));
    a::print(a::bump()); a::print(a::bump());
    a::print(a::TAB[1] + a::NAME.len() as i32 + a::N as i32);
    let _d = D(77);
    a::print(a::add!(3, 4));
    let e = a::E::B(9); if let a::E::B(x) = e { a::print(x); }
    ::a::print(a::NAME.as_bytes()[0] as i32);
}
//@ expected
7
12
5
5
101
101
60
6
7
9
7
9
97
77
