use std::ops::*;
struct B(u8); impl Shl<B> for u8 { type Output = u8; fn shl(self, b: B) -> u8 { self << b.0 } } impl Shl<&B> for u8 { type Output = u8; fn shl(self, b: &B) -> u8 { self << b.0 } } impl Shr<&B> for &u8 { type Output = B; fn shr(self, b: &B) -> B { B(*self >> b.0) } }
fn g<T>(a: T, b: T) -> T where T: Copy, for<'a> &'a T: Shl<&'a T, Output = T> + Shr<T, Output = T> { let c = &a << &b; &c >> b }
fn main() { let (a, b) = (3u8, 2i64); println!("{} {} {} {}", a << &b, &a << b, &a << &b, &a << 1); println!("{} {}", 1u8 << B(2), 1u8 << &B(3)); println!("{}", (&200u8 >> &B(3)).0); println!("{}", g(5u16, 3)); let mut c = 1u128; c <<= &100u8; c >>= &98i128; println!("{c} {}", 1u8.shl(&3usize));
 let v = [1u32, 2]; let s: u32 = v.iter().map(|x| x << 2).fold(0, |a, b| a + b); println!("{s} {}", v.iter().fold(1u32, |a, x| a << x)); }
