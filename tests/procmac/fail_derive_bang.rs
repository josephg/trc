//@ m.rs
use proc_macro::*;
#[proc_macro_derive(D)]
pub fn d(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ main.rs
use m::D;
#[derive(D, Named!)] //~ found `!`
struct A;
fn main() {}
