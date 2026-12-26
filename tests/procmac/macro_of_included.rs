// A `macro_rules` of a file that is included, called beside it, in a crate that is compiled where macros of others are
// known: the first look for calls of those reads the file by itself, and it is not two macros (timezone_provider).
//@ m.rs
extern crate proc_macro; use proc_macro::*;
#[proc_macro_attribute] pub fn test(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ mod outer.rs
include!("inner.rs");
//@ mod inner.rs
#[macro_export] macro_rules! single { ($n:ident) => { pub const $n: me::Norm = me::Norm { a: { const fn test() -> u8 { 3 } test() } }; }; }
//@ main.rs: m
#[macro_use] mod private { include!("./outer.rs"); }
pub struct Norm { pub a: u8 }
use crate as me;
single!(ONE);
#[m::test] fn two() -> u8 { 2 }
fn main() { println!("{} {}", ONE.a, two()); }
