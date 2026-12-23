// The left operand has a type that only the right one tells: a parameter, a struct, a number of 128 bits. With two bounds nothing else does.
use std::ops::*;
trait Into2<T> { fn cast(self) -> T; }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct P(i32, i32, i64);
#[derive(Clone, PartialEq, PartialOrd, Debug)]
struct H(String);
impl Drop for H { fn drop(&mut self) { println!("drop {}", self.0); } }
macro_rules! im { ($($t:ident)*) => { $( impl Into2<u128> for $t { fn cast(self) -> u128 { self as u128 } } impl Into2<i128> for $t { fn cast(self) -> i128 { -(self as i128) } } impl Into2<u64> for $t { fn cast(self) -> u64 { self as u64 } } impl Into2<f32> for $t { fn cast(self) -> f32 { self as f32 } }
    impl Into2<P> for $t { fn cast(self) -> P { P(self as i32, self as i32 + 1, 7) } } impl Into2<H> for $t { fn cast(self) -> H { H(format!("h{self}")) } } )* } }
im! { i32 u16 }
impl Mul for P { type Output = P; fn mul(self, o: P) -> P { P(self.0 * o.0, self.1 * o.1, self.2 * o.2) } }
impl Mul for H { type Output = H; fn mul(self, o: H) -> H { H(format!("{}{}", self.0, o.0)) } }
fn n<T: Mul<Output = T> + PartialOrd + Clone>(b: T, l: T) -> (T, bool, T) where i32: Into2<T>, u16: Into2<T> {
    let x = 3.cast() * b.clone();
    let c = || 4.cast();
    let y = c();
    (x, l > (2 + 1).cast() * b.clone(), y * b)
}
fn same<T: PartialEq + Clone>(b: T) where i32: Into2<T>, u16: Into2<T> {
    let (v, w, p) = ([0.cast(), 1.cast()], (2.cast(), 1), &3.cast());
    println!("{} {} {}", v[0] == b.clone(), w.0 == b.clone(), *p == b);
}
// The operands of a closure without types.
fn call<T: Mul<Output = T> + PartialEq + Clone>(b: T) -> (T, bool) { let (c, d) = (|x, y| x * y, |x, y| { let z = x; z == y }); (c(b.clone(), b.clone()), d(b.clone(), b)) }
fn main() {
    println!("{:?}", n(1u128 << 112, 3));
    println!("{:?}", n(1u128 << 100 | 5, u128::MAX));
    println!("{:?}", n(-(1i128 << 100), 3));
    println!("{:?}", n(1u64 << 50, 3));
    println!("{:?}", n(0.1f32, 3.0));
    println!("{:?}", n(P(1, 2, 3), P(4, 5, 6)));
    println!("{:?}", n(H("b".into()), H("l".into())));
    same(0u128); same(1u64); same(2f32); same(P(3, 4, 7)); same(H("h0".into()));
    println!("{:?} {:?} {:?}", call(1u128 << 60), call(P(1, 2, 3)), call(H("x".into())));
}
