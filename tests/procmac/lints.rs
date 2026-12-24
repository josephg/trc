//@ m.rs
extern crate proc_macro;
use proc_macro::{Delimiter, Group, Ident, Span, TokenStream, TokenTree};

/// An `unsafe` block around the input, which nobody wrote.
#[proc_macro]
pub fn forged(input: TokenStream) -> TokenStream {
    let mut output = TokenStream::new();
    output.extend([TokenTree::from(Ident::new("unsafe", Span::call_site()))]);
    output.extend([TokenTree::from(Group::new(Delimiter::Brace, input))]);
    output
}
/// A fn with an `unsafe` block, a variable without use and a name in another style.
#[proc_macro]
pub fn item(_input: TokenStream) -> TokenStream {
    "pub fn madeUp() -> u8 { let idle = 1; unsafe { *(&5u8 as *const u8) } }".parse().unwrap()
}
//@ main.rs: m
#![forbid(unsafe_code)]
#![deny(unused_variables, non_snake_case)]
m::item!();
fn main() {
    let n = m::forged! { 3 + 4 };
    println!("{n} {}", madeUp());
}
