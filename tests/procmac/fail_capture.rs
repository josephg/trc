//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn id(i: TokenStream) -> TokenStream { i }
//@ main.rs: m
fn main() {
    let a = 0;
    println!(m::id!("{a}")); //~ there is no argument named `a`
}
