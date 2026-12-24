// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn x(_: TokenStream, i: TokenStream) -> TokenStream { let mut o: TokenStream = "#[m::x]".parse().unwrap(); o.extend(i); o }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[m::x] fn f() {} //~ recursion limit reached while expanding `x`
fn main() {}
