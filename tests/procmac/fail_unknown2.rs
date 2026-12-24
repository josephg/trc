// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[derive(m::X)] struct A { #[x] a: u8, #[y] pub b: u8 } //~ cannot find attribute `y` in this scope
fn main() {}
