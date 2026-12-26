//@ m.rs
// Text that a proc macro parses: a doc comment is an attribute there, also if nothing follows, and many without text.
extern crate proc_macro;
use proc_macro::*;
fn show(t: &str) -> String { let t: TokenStream = t.parse().unwrap(); t.into_iter().count().to_string() }
#[proc_macro]
pub fn docs(_: TokenStream) -> TokenStream {
    let l = [show("/// one\n"), show("struct A; /// two"), show("//! three\n"), show("///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\n///\nfn f() {}")];
    format!("{:?}", l.join("|")).parse().unwrap()
}
#[proc_macro]
pub fn item(_: TokenStream) -> TokenStream {
    let t: TokenStream = "/// four\nstruct B;".parse().unwrap();
    let n = t.into_iter().count();
    format!("{n}").parse().unwrap()
}
//@ main.rs: m
fn main() {
    println!("{}", m::docs!());
    println!("{}", m::item!());
}
