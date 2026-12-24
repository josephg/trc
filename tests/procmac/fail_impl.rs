// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
struct T; impl T { #[nope] fn f() {} } //~ cannot find attribute `nope` in this scope
fn main() {}
