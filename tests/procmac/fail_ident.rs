// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn x(_: TokenStream) -> TokenStream { TokenTree::from(Ident::new("a b", Span::call_site())).into() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
m::x!(); //~ is not a valid identifier
fn main() {}
