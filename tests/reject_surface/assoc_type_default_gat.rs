#![allow(invalid_type_param_default)]
// The lint is for fns and impls: here it stays an error.
trait T { type A<U = u32>; }
fn main() {}
