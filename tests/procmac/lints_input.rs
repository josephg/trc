//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro]
pub fn same(input: TokenStream) -> TokenStream { input }
//@ main.rs: m
#![deny(unused_variables)]
fn main() {
    m::same! { let idle = 1; } //~ unused variable: `idle`
}
