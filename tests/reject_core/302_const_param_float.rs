#![feature(adt_const_params)]
#[derive(PartialEq, Eq)] struct F(f32); struct S<const X: F>; fn main() {}
