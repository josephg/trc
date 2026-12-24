// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { std::process::exit(7) }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
use m::X;
#[derive(X)] struct A; //~ ended without an answer (exit status: 7)
fn main() {}
