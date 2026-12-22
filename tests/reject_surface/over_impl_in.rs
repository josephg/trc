#![feature(impl_restriction, final_associated_functions)]
mod a { pub mod b { pub impl(in crate::a) trait T {} } } impl a::b::T for u8 {} fn main() {}
