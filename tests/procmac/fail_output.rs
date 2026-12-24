// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { "fn f() { let x: u8 = true; }".parse().unwrap() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[derive(m::X)] struct A; //~ mismatched types
fn main() {}
