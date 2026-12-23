// Large alignments of fields without a size: the tag of an enum in front of them stays small.
use std::mem::*;
#[repr(align(32))] struct T2;
type F1 = (u128, Option<T2>, Option<Option<i32>>);
struct A(*const dyn Fn(), F1, [u128; 8]); struct B(u128, F1, [u128; 8]); struct C(u128, F1, ([u128; 6], T2)); struct D(u128, F1, [u128; 12]); struct E(F1, [u128; 8]); struct G(F1, [u128; 4]);
struct H(Option<Option<i32>>, [u64; 4], u16); struct I(u64, (u64, Option<Option<i32>>), [u64; 4]);struct J(u64, (u64, bool), [u64; 4]);
macro_rules! t { ($($a:ty)*) => { $(println!("{} {:?}", stringify!($a), (offset_of!($a, 0), offset_of!($a, 1), size_of::<$a>()));)* }; }
#[repr(align(64))] struct Z64; #[repr(align(128))] struct Z128; enum K<Z> { V0, V1, V2(i32), V3(Option<Z>) }
fn main() { t!(A B C D E G H I J F1); println!("{} {} {}", size_of::<K<T2>>(), size_of::<K<Z64>>(), size_of::<Option<K<Z128>>>()); }
