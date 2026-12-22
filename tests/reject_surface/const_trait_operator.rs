#![feature(const_trait_impl, const_ops)]
struct S; impl std::ops::Neg for S { type Output = u8; fn neg(self) -> u8 { 1 } } const X: u8 = -S; fn main() {}
