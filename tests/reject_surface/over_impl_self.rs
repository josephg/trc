#![feature(impl_restriction, final_associated_functions)]
mod a { pub impl(self) trait T {} } impl a::T for u8 {} fn main() {}
