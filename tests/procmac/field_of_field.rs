// `self.0.#field` in `quote!` has a number `0.`, with the dot: the field and the dot behind it, for rustc's parser too
// (bevy_reflect).
//@ m.rs
extern crate proc_macro;
use proc_macro::{Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};
fn field(of: &str, number: &str, name: &str) -> TokenStream {
    let number: Literal = number.parse().unwrap();
    let dot = TokenTree::from(Punct::new('.', Spacing::Alone));
    [Ident::new(of, Span::call_site()).into(), dot, number.into(), Ident::new(name, Span::call_site()).into()].into_iter().collect()
}
#[proc_macro]
pub fn first(_: TokenStream) -> TokenStream {
    field("x", "0.", "value")
}
#[proc_macro]
pub fn second(_: TokenStream) -> TokenStream {
    let mut all = field("x", "1.0", "value");
    let dot = TokenTree::from(Punct::new('.', Spacing::Alone));
    let last = all.clone().into_iter().last().unwrap();
    all = all.into_iter().take(3).chain([dot, last]).collect();
    all
}
//@ main.rs: m
struct Inner {
    value: u8,
}
fn main() {
    let x = (Inner { value: 3 }, (Inner { value: 4 },));
    println!("{} {}", m::first!(), m::second!());
}
