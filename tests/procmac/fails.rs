// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn panics(_: TokenStream) -> TokenStream { panic!("no {}", "luck") }
//@ a.rs: m
fn main() { let x = m::panics!(a); } //~ proc macro `panics`: it panicked: no luck
