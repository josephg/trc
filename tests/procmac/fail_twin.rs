//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn inline(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ a.rs: m
use m::*;
#[inline] //~ `inline` is ambiguous
fn g() {}
fn main() {}
