// Intrinsics that the program declares, as core does, without a body.
#![feature(intrinsics, rustc_attrs)]
#![allow(internal_features)]
#[rustc_intrinsic] pub const fn size_of<T>() -> usize;
#[rustc_intrinsic] #[rustc_nounwind] pub const unsafe fn unchecked_add<T: Copy>(x: T, y: T) -> T;
#[rustc_intrinsic] unsafe fn transmute<T, U>(e: T) -> U;
mod m { #[rustc_intrinsic] pub const fn needs_drop<T: ?Sized>() -> bool; #[rustc_intrinsic] pub const fn ctpop<T: Copy>(x: T) -> u32; }
use m::{ctpop as pop, *};
const N: usize = size_of::<[u16; 5]>();
fn size<T>(_: &T) -> usize { const { size_of::<T>() } }
struct D; impl Drop for D { fn drop(&mut self) {} }
fn main() {
    #[rustc_intrinsic] const fn bswap<T: Copy>(x: T) -> T;
    assert!(4 == const { size_of::<u32>() } && N == 10 && size(&[1u64; 3]) == 24);
    assert!(unsafe { unchecked_add(3u8, 4) } == 7 && pop(0xf0f0u16) == 8 && bswap(1u16) == 256);
    assert!(unsafe { transmute::<[u8; 4], u32>([1, 0, 0, 0]) } == 1);
    let d = const { needs_drop::<D>() && !needs_drop::<u8>() }; assert!(d);
}
