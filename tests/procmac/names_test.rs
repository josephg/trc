// only as a crate of macros
//@ t.rs
// Macros named like those of the library: an import hides these, also those that the language knows by their names.
extern crate proc_macro; use proc_macro::*;
#[proc_macro_attribute] pub fn test(a: TokenStream, i: TokenStream) -> TokenStream { let s = i.to_string().replace("async ", ""); let s = s.replace("{", &std::format!("{{ println!(\"by mine {a}\");")); std::format!("#[::core::prelude::v1::test] {s}").parse().unwrap() }
#[proc_macro_derive(Debug, attributes(debug))] pub fn d(i: TokenStream) -> TokenStream { let mut n = i.into_iter().skip_while(|t| t.to_string() != "struct"); n.next(); let n = n.next().unwrap(); std::format!("impl std::fmt::Debug for {n} {{ fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{ f.write_str(\"mine {n}\") }} }}").parse().unwrap() }
#[proc_macro_attribute] pub fn test_case(a: TokenStream, i: TokenStream) -> TokenStream { std::format!("{i} mod cases {{ #[test] fn case() {{ super::given({a}) }} }}").parse().unwrap() }
//@ test
//@ main.rs: t
#![allow(dead_code)]
#[cfg(test)]
mod a {
    use t::test;
    #[test]
    async fn one() { assert_eq!(1, 1); }
    #[test(flavor = 3)]
    async fn two() {}
    #[test] #[should_panic(expected = "oh")]
    async fn three() { panic!("oh no") }
    #[test] #[ignore = "why"]
    fn four() { panic!() }
    #[std::prelude::v1::test]
    fn five() { println!("plain"); }
}
#[cfg(test)]
mod b {
    #[test] fn six() { println!("six"); }
    #[derive(Debug, PartialEq)] struct S;
    #[test] #[should_panic] fn seven() { assert_eq!(format!("{S:?}"), ""); }
}
mod c {
    use t::Debug;
    #[derive(Clone, Debug, Default)] pub struct S { #[debug(skip)] a: u8 }
    #[cfg_attr(test, test)] fn eight() { println!("{:?}", S::default().clone()); }
    #[derive(Clone, std::fmt::Debug)] pub enum E { A(S) }
}
mod e {
    // Of the library, though the crate knows another one. Not there without `--test`: nothing in it is looked at.
    #[cfg(not(test))]
    pub mod off { #[test] fn nine() { no_such_macro!(1); } #[test] #[inline] fn ten() -> NoSuchType { nor_this!() } }
}
#[cfg(test)]
mod d {
    use t::test_case;
    #[test_case(7)]
    fn given(n: u8) { assert_eq!(n, 7); }
}
fn main() { use t::Debug; #[derive(Debug)] struct L; println!("{:?} {L:?}", c::E::A(c::S::default())); }
