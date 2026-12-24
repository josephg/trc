// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { std::process::abort() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[derive(m::X)] struct A; //~ ended without an answer (signal: 6
fn main() {}
