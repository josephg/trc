// Shifts by references, of and by every integer type.
use std::ops::{Shl, ShlAssign, Shr, ShrAssign};
fn all<T>(a: T, b: T) -> (T, T) where T: Copy + Shl<u8, Output = T> + for<'a> Shl<&'a u8, Output = T> + for<'a> Shr<&'a i64, Output = T> + Shr<T, Output = T> + for<'a> ShlAssign<&'a usize> + for<'a> ShrAssign<&'a T>, for<'b> &'b T: Shl<i32, Output = T> + Shr<u16, Output = T> { let mut x = (a << &3u8 << 1u8) >> &2i64; x <<= &1usize; x >>= &b; (x >> b, &(&x << 2) >> 1u16) }
#[derive(Debug, PartialEq)] struct M(u8);
impl Shl<M> for u8 { type Output = M; fn shl(self, r: M) -> M { M(self << r.0) } }
impl Shl<&M> for u8 { type Output = M; fn shl(self, r: &M) -> M { M(self << &r.0) } }
macro_rules! t { ($($t:ty)*) => { $( println!("{} {:?}", stringify!($t), all::<$t>(5, 1)); )* } }
fn main() {
    t!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
    let (a, b, c) = (3u8, 2i128, 200i64); println!("{} {} {} {}", a << &b, &a << &b, &a << b, &c >> &a); println!("{} {}", 1u8 << &3, &1i64 << 40);
    let mut d = 1u32; d <<= &4; d >>= &a; d <<= 2u8; println!("{d}"); println!("{:?} {:?}", 1u8 << M(2), 1u8 << &M(3));
    println!("{}", [1u32, 2, 3].iter().fold(1u64, |x, s| x << s)); println!("{:?}", [1u8, 2].iter().zip(&[3u32, 4]).map(|(x, s)| x << s).collect::<Vec<_>>());
    println!("{}", 7i32 >> &std::hint::black_box(1u8));
}
