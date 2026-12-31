// The type of an alias is a call of a macro, and another crate names the alias (specs, by nougat).
//@ m.rs
extern crate proc_macro; use proc_macro::*;
#[proc_macro] pub fn first(i: TokenStream) -> TokenStream { i.into_iter().take_while(|t| t.to_string() != ",").collect() }
//@ a.rs: m
pub struct Of<T>(pub T);
pub type One<T> = m::first!(Of<T>, u8);
pub type Lent<'a, T> = Option<m::first!(&'a Of<T>, u8)>;
pub fn one() -> One<u8> { Of(3) }
//@ main.rs: a
fn get<'a>(x: &'a a::One<u8>) -> a::Lent<'a, u8> { Some(x) }
fn main() { let x: a::One<u8> = a::one(); println!("{} {}", x.0, get(&x).unwrap().0); let y: a::One<char> = a::Of('c'); println!("{}", y.0); }
