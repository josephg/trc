struct R;
struct Q<const N: u8>;
struct F<const X: bool>;
const M: i32 = 3;
impl R { fn m<const N: u8>(&self) -> u8 { N } }
fn f<const N: u8>() -> u8 { N }
type A = [u8; 3u8]; //~ ERROR E0308
type B = [u8; M]; //~ ERROR E0308
type C = F<1>; //~ ERROR E0308
type D = Q<true>; //~ ERROR E0308
impl Q<4u32> {} //~ ERROR E0308
fn g() { R.m::<1u16>(); } //~ ERROR E0308
fn h() { f::<M>(); } //~ ERROR E0308
fn i() { let _: [u8; 2i32]; } //~ ERROR E0308
fn main() {}
