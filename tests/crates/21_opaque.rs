//@ shape.rs:
pub trait Shape { fn area(&self) -> i32; fn twice(&self) -> i32 { self.area() * 2 } }
struct Sq(i32, [u8; 9]);
impl Shape for Sq { fn area(&self) -> i32 { self.0 * self.0 + self.1[8] as i32 } }
pub fn sq(n: i32) -> impl Shape { Sq(n, [1; 9]) }
pub fn adder(n: i32) -> impl Fn(i32) -> i32 { move |x| x + n }
#[inline] pub fn both<T: Copy>(t: T) -> impl Fn() -> (T, T) { move || (t, t) }
pub fn takes(s: &impl Shape) -> i32 { s.twice() }
pub struct P; impl P { pub fn pair(&self) -> (impl Shape, u8) { (Sq(1, [0; 9]), 3) } }
pub struct Raw(*const u8); impl Shape for Raw { fn area(&self) -> i32 { 8 } }
pub fn raw() -> impl Shape { Raw(0 as *const u8) }
pub fn inner() -> i32 { takes(&sq(2)) }
//@ mid.rs: shape
pub use shape::*;
pub fn wrap(n: i32) -> impl Shape { shape::sq(n + 1) }
pub fn twice(n: i32) -> impl Fn(i32) -> i32 { let f = adder(n); move |x| f(f(x)) }
//@ main.rs: shape mid io
use shape::Shape;
fn here(n: i32) -> impl Shape { mid::wrap(n) }
fn send<T: Send>(t: T) -> T { t }
fn main() {
    assert!(send(shape::sq(1)).area() == 2 && send(mid::wrap(0)).area() == 2 && send(shape::both('a'))().0 == 'a' && shape::raw().area() == 8);
    let s = shape::sq(3);
    assert!(s.area() == 10 && shape::takes(&s) == 20 && shape::inner() == 10);
    assert!(shape::adder(2)(3) == 5 && mid::twice(5)(1) == 11 && shape::both(4u8)() == (4, 4));
    assert!(mid::wrap(1).area() == 5 && here(2).twice() == 20);
    let (p, n) = shape::P.pair();
    assert!(p.area() == 1 && n == 3 && std::mem::size_of_val(&p) == 16);
    io::s("ok\n");
}
//@ expected
ok
