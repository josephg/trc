// NonZero of 128 bits through fns: an Option around it has its own tag with us.
use std::num::NonZero;
#[inline(never)] fn a(x: u128) -> Option<NonZero<u128>> { NonZero::new(x) }
#[inline(never)] fn b(x: NonZero<u128>) -> NonZero<u128> { x }
#[derive(Clone, Copy)] #[repr(transparent)] struct W(u128); #[inline(never)] fn c(x: W) -> W { x } #[inline(never)] fn d(x: Option<W>) -> Option<W> { x }
#[derive(Clone, Copy)] #[repr(transparent)] struct V((u64, u64)); #[inline(never)] fn e(x: V) -> V { x }
fn main() { println!("{}", c(W(5)).0); println!("{}", d(Some(W(6))).unwrap().0); println!("{:?}", e(V((1, 2))).0);
 let x = unsafe { NonZero::<u128>::new_unchecked(7) }; println!("{}", x.get()); println!("{}", b(x).get()); println!("{}", a(8).unwrap().get()); println!("{}", NonZero::<u128>::new(9).unwrap()); println!("{:?}", NonZero::<i128>::new(-5)); }
