// What could be imported for an unknown name is looked for among all modules, but not in the crate of macros.
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro]
pub fn five(_: TokenStream) -> TokenStream {
    "5".parse().unwrap()
}
//@ main.rs: m
fn main() {
    let _map: HashMap<u8, u8> = [(m::five!(), 1)].into(); //~ use std::collections::HashMap;
}
