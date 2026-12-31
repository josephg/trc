// Constants as arguments, with and without the type behind the number.
#![allow(dead_code, unused_variables, unused_mut)]
const L: usize = 3; const M: i32 = 3; const B: bool = true;
struct Q<const N: u8>; struct F<const X: bool>;
impl Q<4> { fn g() {} } impl Q<4u8> { fn h() {} }
fn f<const N: u8>() -> u8 { N }
fn u<const N: usize>() -> usize { N }
const T: u8 = 2;
fn main() { let a = [0u8; L]; let b = [1u8; 3usize]; f::<4u8>(); f::<T>(); u::<L>(); u::<4>(); let x: F<B> = F::<true>; Q::<4>::g(); Q::<4>::h(); assert_eq!(a.len(), u::<{ L }>()); let y: Q<4> = Q::<4u8>; }
