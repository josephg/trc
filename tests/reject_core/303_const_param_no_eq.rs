#![feature(adt_const_params)]
struct F(u8); struct S<const X: F>; fn main() {}
