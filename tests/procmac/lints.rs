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
/// The input, whose groups are made anew as crates of macros do it.
#[proc_macro_attribute]
pub fn same(_: TokenStream, input: TokenStream) -> TokenStream {
    input.into_iter().map(|t| match t {
        TokenTree::Group(g) => {
            let mut new = Group::new(g.delimiter(), same(TokenStream::new(), g.stream()));
            new.set_span(g.span());
            new.into()
        }
        t => t,
    }).collect()
}
/// A fn that leaves in the middle, all of it at the place of the name in `derive`.
#[proc_macro_derive(Leaves)]
pub fn leaves(_: TokenStream) -> TokenStream {
    "impl Other { pub fn leave(x: u8) -> u8 { if x > 1 { return 1; } std::cmp::max(x, 0) } }".parse().unwrap()
}
//@ main.rs: m
#![forbid(unsafe_code)]
#![deny(unused_variables, non_snake_case, unreachable_code)]
m::item!();
use m::Leaves;
trait Named { #[allow(non_snake_case)] fn otherStyle() -> u8; }
struct Own;
#[derive(Leaves, Debug, PartialEq)]
struct Other;
#[m::same]
impl Named for Own { fn otherStyle() -> u8 { 6 } }
fn main() {
    let n = m::forged! { 3 + 4 };
    println!("{n} {} {} {} {:?}", madeUp(), Own::otherStyle(), Other::leave(3), Other == Other);
}
