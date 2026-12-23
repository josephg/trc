// An operand is made what the only impl that fits takes.
use std::ops::*;
struct V(Vec4); struct Vec4([u64; 4]);
impl Deref for Vec4 { type Target = [u64]; fn deref(&self) -> &[u64] { &self.0 } }
impl MulAssign<&[u64]> for Vec4 { fn mul_assign(&mut self, r: &[u64]) { let mut i = 0; while i < 4 { self.0[i] *= r[i]; i += 1; } } }
impl Mul<&[u64]> for &Vec4 { type Output = u64; fn mul(self, r: &[u64]) -> u64 { self.0[0] * r[0] } }
struct S; fn bar() {}
impl Index<fn()> for S { type Output = u8; fn index(&self, _: fn()) -> &u8 { &7 } }
impl MulAssign<&V> for V { fn mul_assign(&mut self, r: &V) { self.0 *= &r.0; } }
impl PartialEq<&[u64]> for V { fn eq(&self, _: &&[u64]) -> bool { true } }
fn main() {
    let mut a = V(Vec4([1, 2, 3, 4])); let b = V(Vec4([2, 3, 4, 5]));
    a *= &b;
    assert!(a.0.0[3] == 20);
    assert!(&a.0 * &b.0 == 4);
    assert!(S[bar] == 7);
}
