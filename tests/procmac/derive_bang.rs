//@ m.rs
// An attribute macro named `derive`, which takes `A!` as well: the name that a `use` brings goes before the one of the language.
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn derive(args: TokenStream, item: TokenStream) -> TokenStream {
    let l: Vec<TokenTree> = args.into_iter().collect();
    let (mut plain, mut calls) = (String::new(), String::new());
    for (i, t) in l.iter().enumerate() {
        let TokenTree::Ident(n) = t else { continue };
        if matches!(l.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!') { calls += &format!("{n}! {{ {item} }}"); } else { plain += &format!("{n},"); }
    }
    format!("#[::core::prelude::v1::derive({plain})] {item} {calls}").parse().unwrap()
}
//@ main.rs: m
use m::derive;
macro_rules! Named { ($(#[$a:meta])* $v:vis struct $n:ident $($rest:tt)*) => { impl $n { const NAME: &'static str = stringify!($n); } }; }
#[derive(Debug, Named!, Clone)]
struct A { x: u8 }
#[derive(Debug, Clone)]
struct B(u8);
fn main() {
    println!("{} {:?} {:?}", A::NAME, A { x: 1 }.clone(), B(2).clone());
}
