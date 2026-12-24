//@ k.rs
extern crate proc_macro;
use proc_macro::*;
fn mine(i: TokenStream, k: &str) -> TokenStream {
    let n = i.into_iter().filter_map(|t| if let TokenTree::Ident(i) = t { Some(i.to_string()) } else { None }).last().unwrap();
    std::format!("impl {n} {{ pub fn {k}() -> u8 {{ 7 }} }}").parse().unwrap()
}
#[proc_macro_derive(MyDebug)]
pub fn debug(i: TokenStream) -> TokenStream { mine(i, "debug") }
#[proc_macro_derive(Nothing)]
pub fn nothing(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ main.rs: k
// A `use` that gives a derive the name of one of the library hides that one, but only where it is.
#[derive(Debug)] struct Out(u8);
mod a {
    #[derive(Debug, Clone)] pub struct S;
    use k::MyDebug as Debug;
}
mod b {
    use k::Nothing as Copy;
    #[derive(Copy)] pub struct S;
}
mod c {
    pub use k::MyDebug as Hash;
    pub mod d { use super::Hash; #[derive(Hash, PartialEq)] pub struct T; }
}
fn main() {
    println!("{:?} {} {}", Out(1), a::S::debug(), c::d::T::debug());
    let _ = (a::S.clone(), b::S, c::d::T == c::d::T);
}
