// The left operand has a type that only the right one tells: a parameter, a struct, a number of 128 bits.
use std::ops::*;
trait Into2<T> { fn cast(self) -> T; }
impl Into2<u128> for i32 { fn cast(self) -> u128 { self as u128 } }
impl Into2<u64> for i32 { fn cast(self) -> u64 { self as u64 } }
impl Into2<P> for i32 { fn cast(self) -> P { P(self, self + 1, 7) } }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct P(i32, i32, i64);
impl Mul for P { type Output = P; fn mul(self, o: P) -> P { P(self.0 * o.0, self.1 * o.1, self.2 * o.2) } }
fn n<T: Mul<Output = T> + PartialOrd + Copy>(b: T, l: T) -> (T, bool, T) where i32: Into2<T> { let x = 3.cast() * b; (x, l > (2 + 1).cast() * b, 5.cast() * 2.cast() * b) }
fn main() {
    println!("{:?}", n(1u128 << 112, 3));
    println!("{:?}", n(1u128 << 100 | 5, u128::MAX));
    println!("{:?}", n(1u64 << 50, 3));
    println!("{:?}", n(P(1, 2, 3), P(4, 5, 6)));
}
