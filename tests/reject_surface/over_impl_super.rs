#![feature(impl_restriction, final_associated_functions)]
mod a { pub mod b { pub impl(super) unsafe trait T {} } } unsafe impl a::b::T for u8 {} fn main() {}
