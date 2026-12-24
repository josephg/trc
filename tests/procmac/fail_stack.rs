// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn x(a: TokenStream, i: TokenStream) -> TokenStream { fn f(n: u64) -> u64 { if std::hint::black_box(n) == 0 { 0 } else { f(n + 1) + 1 } } if f(1) == 0 { a } else { i } }
//@ env
DERUST_MACRO_SECONDS=20
//@ a.rs: m
#[m::x] fn f() {} //~ custom attribute `x`: the program of the macro ended without an answer
fn main() {}
