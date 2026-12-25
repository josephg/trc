//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
/// A fn that leaves, all of it at the place of the derive's name. In the list of the derive it looks like an operand before others.
#[proc_macro_derive(Early)]
pub fn early(_input: TokenStream) -> TokenStream {
    "impl S { pub fn early(n: u8) -> u8 { match n { 4 => { return 7; } _ => {} } n } }".parse().unwrap()
}
//@ main.rs: m
#![deny(unreachable_code)]
#![allow(unused_variables)]
#[derive(Clone, m::Early)]
struct S { a: u8, b: u8 }
fn main() {
    let s = S { a: 1, b: 2 }.clone();
    println!("{} {} {}", S::early(s.a), S::early(s.b + 2), s.b);
}
