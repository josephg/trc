//@ k.rs
extern crate proc_macro;
use proc_macro::*;
fn mine(i: TokenStream, k: &str) -> TokenStream {
    let n = i.into_iter().filter_map(|t| if let TokenTree::Ident(i) = t { Some(i.to_string()) } else { None }).last().unwrap();
    std::format!("impl {n} {{ pub fn {k}() -> u8 {{ 7 }} }}").parse().unwrap()
}
#[proc_macro_derive(Debug)]
pub fn debug(i: TokenStream) -> TokenStream { mine(i, "debug") }
#[proc_macro_derive(Clone)]
pub fn clone(i: TokenStream) -> TokenStream { mine(i, "cloned") }
#[proc_macro_derive(Copy)]
pub fn copy(i: TokenStream) -> TokenStream { mine(i, "copy") }
#[proc_macro_attribute]
pub fn test(_: TokenStream, i: TokenStream) -> TokenStream { std::format!("{i} pub const TEST: u8 = 3;").parse().unwrap() }
#[proc_macro]
pub fn vec(_: TokenStream) -> TokenStream { "8u8".parse().unwrap() }
//@ main.rs: k
mod a {
    use k::Debug;
    #[derive(Debug)] pub struct S;
    #[derive(Clone, Debug)] pub struct T;
    impl std::fmt::Debug for S { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("own") } }
    // The one of the library is there with its path.
    #[derive(std::fmt::Debug)] pub struct U;
}
mod b {
    pub use k::Clone;
    // Not hidden here.
    #[derive(Debug, Clone)] pub struct S;
}
mod c { use crate::b::Clone; #[derive(Clone, Copy)] pub struct S; impl std::clone::Clone for S { fn clone(&self) -> S { *self } } }
mod d { use k::Copy; #[derive(Copy)] pub struct S; }
mod e { use k::test; #[test] pub fn f() -> u8 { 4 } }
mod f { #[test] fn f() { nothing(); } }
mod g { #[k::test] fn f() {} #[derive(k::Debug, Debug)] pub struct S; }
fn main() {
    println!("{:?} {} {:?}", a::S, a::S::debug() + a::T::debug(), a::U);
    let _ = a::T.clone();
    println!("{:?} {} {} {}", b::S, b::S::cloned(), c::S::cloned(), d::S::copy());
    let s = c::S; let _t = s; let _u = s;
    println!("{} {} {} {:?} {}", e::f(), e::TEST, g::TEST, g::S, g::S::debug());
    { use k::vec; println!("{}", vec![1, 2]); }
    println!("{:?}", vec![1, 2]);
    use k::Debug;
    #[derive(Debug)] struct L;
    println!("{}", L::debug());
}
