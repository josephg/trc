// The constructor of a variant is a fn without a `fn`: what stands behind it is none of its signature.
#![allow(dead_code)]
enum E {
    A(u8),
    B(u8, u16),
}
fn f(x: impl Copy + Into<u32>) -> u32 {
    x.into()
}
struct S(u8);
fn g(x: &(impl Copy + Into<u32>)) -> u32 {
    (*x).into()
}
fn main() {
    let E::A(x) = E::A(1) else { panic!() };
    assert_eq!(f(x) + g(&S(2).0), 3);
}
