// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(X, attributes(x))]
pub fn x(_: TokenStream) -> TokenStream { loop { std::thread::sleep(std::time::Duration::from_secs(1)) } }
//@ env
DERUST_MACRO_SECONDS=2
//@ a.rs: m
#[derive(m::X)] //~ proc-macro derive `X`: no answer from the macro within 2 s
struct A;
fn main() {}
