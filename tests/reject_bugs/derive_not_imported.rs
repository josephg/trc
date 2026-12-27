// This macro is not in the prelude, unlike the others of the library that can be derived.
#![feature(adt_const_params)]

#[derive(PartialEq, Eq, ConstParamTy)] //~ ERROR
struct Size(u8);

fn main() {}
