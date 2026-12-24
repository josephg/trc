#![feature(impl_restriction)]
mod a {
    pub mod b {}
    pub impl(in crate::a::b) trait T {} //~ ERROR ancestor modules
}
fn main() {}
