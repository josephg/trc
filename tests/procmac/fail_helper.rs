//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn attr(_: TokenStream, i: TokenStream) -> TokenStream { i }
#[proc_macro_derive(Empty, attributes(help))]
pub fn empty(_: TokenStream) -> TokenStream { TokenStream::new() }
//@ a.rs: m
use m::{attr as help, Empty};
#[help] //~ `help` is ambiguous
#[derive(Empty)]
struct S;
fn main() {}
