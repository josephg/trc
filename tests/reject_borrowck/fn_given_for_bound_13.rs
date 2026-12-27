// lifetime
pub fn e1<'a: 'a>(x: &'a u8) -> &'a u8 { x } pub fn l1<'a>(x: &'a u8) -> &'a u8 { x } pub fn l2<'a>(x: &'a u8, y: &'a u8) -> &'a u8 { x } pub fn s1(x: &'static u8) -> &'static u8 { x } pub fn hk<F: Fn(&u8) -> &u8>(f: F) {} pub fn h2<F: for<'x, 'y> Fn(&'x u8, &'y u8) -> &'x u8>(f: F) {} pub fn h3<T, U, F: Fn(T) -> U>(x: T, f: F) -> U { f(x) } pub fn h4<'q, F: Fn(&'q u8) -> &'q u8>(x: &'q u8, f: F) -> &'q u8 { f(x) } pub fn h5<F: Fn(&u8)>(f: F) {} pub fn n5(x: &'static u8) {}
struct W<'a>(&'a u8); fn a<'a>(v: &'a [u8]) -> Vec<W<'static>> { v.iter().map(W).collect() } //~ ERROR
fn main() {}
