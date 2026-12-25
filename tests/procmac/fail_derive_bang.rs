//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(D)]
pub fn d(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ main.rs: m
use m::D;
#[derive(D, Named!)] //~ found `!`
struct A;
fn main() {}
