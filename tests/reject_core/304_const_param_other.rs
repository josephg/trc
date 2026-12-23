#![feature(adt_const_params)]
#[derive(PartialEq, Eq, std::marker::ConstParamTy)] struct F(u8); struct S<const X: F>; fn main() { let _x: S<{ F(1) }> = S::<{ F(2) }>; }
