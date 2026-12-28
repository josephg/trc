// What would fail for some numbers, but not for the one that the call tells, or for a reference, which has an impl.
use std::ops::*;
#[derive(Debug)]
struct A(u32);
impl Shl<i32> for A {
    type Output = A;
    fn shl(self, n: i32) -> A {
        A(self.0 + n as u32)
    }
}
impl Div<i32> for A {
    type Output = u8;
    fn div(self, n: i32) -> u8 {
        self.0 as u8 + n as u8
    }
}
fn main() {
    let wide = |x| x << 40;
    println!("{}", wide(1u64));
    let widest = |x| x >> 100;
    println!("{}", widest(5u128 << 110));
    let own = |x| x << 40;
    println!("{:?}", own(A(2)));
    let parts = |x| x / 0;
    println!("{}", parts(A(7)));
    let rest = |x| x % 0.0;
    println!("{}", rest(1.5f32).is_nan());
    let never = |x| x << 40;
    if std::env::args().count() > 9 {
        println!("{}", never(&1u32));
    }
}
