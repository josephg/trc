// What the orphan rule allows.
use std::ops::{Add, Mul, Neg};
struct S(i32); struct G<T>(T);
impl Mul<S> for i32 { type Output = i32; fn mul(self, s: S) -> i32 { self * s.0 } }
impl Mul<&S> for i32 { type Output = i32; fn mul(self, s: &S) -> i32 { self * s.0 } }
impl<'a> Neg for &'a S { type Output = S; fn neg(self) -> S { S(-self.0) } }
impl<T: Add<Output = T>> Add<T> for G<T> { type Output = T; fn add(self, t: T) -> T { self.0 + t } }
impl From<S> for i32 { fn from(s: S) -> i32 { s.0 } }
impl PartialEq<S> for Option<i32> { fn eq(&self, s: &S) -> bool { match self { Some(x) => *x == s.0, None => false } } }
trait My { fn my(&self) -> i32; } impl<T> My for Option<T> { fn my(&self) -> i32 { 7 } } impl My for u8 { fn my(&self) -> i32 { 8 } }
fn main() { let x: i32 = S(3).into(); let ok = 2 * S(3) == 6 && 2 * &S(4) == 8 && (-&S(5)).0 == -5 && G(1) + 2 == 3 && x == 3 && Some(1) == S(1) && Some(2).my() + 1u8.my() == 15; if !ok { panic!(); } }
