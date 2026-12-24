// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn x(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[derive(m::Y)] struct A; //~ cannot find derive macro `Y` in this scope
fn main() {}
