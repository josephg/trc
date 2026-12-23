// flags: -C overflow-checks=off
// Those fns of the library that do as the program does.
use std::{hint::black_box as b, ops::*};
fn main() {
    let f: fn(u8, u8) -> u8 = Add::add; println!("{} {} {}", b(f)(200, 100), &b(200u8) + &b(100), Neg::neg(b(i128::MIN)));
    println!("{} {}", Shl::<i64>::shl(b(3u8), b(9)), Shr::<u8>::shr(b(77u8), b(9)));
    let mut x = b(200u8); AddAssign::add_assign(&mut x, 100); MulAssign::mul_assign(&mut x, 77); ShlAssign::<u32>::shl_assign(&mut x, 9); println!("{x}");
    println!("{} {} {} {}", b(200u8).pow(3), b(i8::MIN).abs(), b(200u8).next_power_of_two(), b(250u8).next_multiple_of(100));
    println!("{} {}", [b(200u8), 100].iter().sum::<u8>(), [b(200u8), 100].into_iter().product::<u8>());
    let mut r = b(254u8)..; r.next(); r.next(); println!("{:?} {:?}", r.next(), r.nth(255));
}
