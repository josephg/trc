// The tag of an enum is as wide as the first field in memory is aligned, which may be one without a size.
#![allow(dead_code)]
use std::mem::{offset_of, size_of};
use std::num::NonZero;
#[repr(align(16))] struct Z;
#[repr(align(64))] enum A { V0(&'static str, Z), V1 }
enum B { V0(NonZero<u128>, [u64; 4], [u8; 5]), V1(Option<[u32; 3]>, [i128; 0]) }
enum C { V0(u64, [u32; 0]), V1(u64) }
struct S { f0: (i8, A), f1: [usize; 2], f2: [Option<usize>; 2] }
struct T { f0: u64, f1: Option<Result<u64, u128>>, f2: [B; 1], f3: (u32, bool) }
struct U { f0: C, f1: Option<usize>, f2: [u64; 2] }
fn main() {
    println!("{} {} {} {}", size_of::<S>(), offset_of!(S, f0), offset_of!(S, f1), offset_of!(S, f2));
    println!("{} {} {} {} {}", size_of::<T>(), offset_of!(T, f0), offset_of!(T, f1), offset_of!(T, f2), offset_of!(T, f3));
    println!("{} {} {} {}", size_of::<U>(), offset_of!(U, f0), offset_of!(U, f1), offset_of!(U, f2));
    println!("{} {} {}", size_of::<Option<A>>(), size_of::<Option<B>>(), size_of::<Option<C>>());
}
