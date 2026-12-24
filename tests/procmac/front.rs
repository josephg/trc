//@ m.rs
extern crate proc_macro;
use proc_macro::*;
/// Makes `struct NAME;` of a struct, behind an item that says what it was given.
#[proc_macro_attribute]
pub fn unit(_: TokenStream, i: TokenStream) -> TokenStream {
    let text = i.to_string();
    let name = i.into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    format!("impl {name} {{ const TEXT: &'static str = {text:?}; }} pub struct {name};").parse().unwrap()
}
/// A macro that says what the item is.
#[proc_macro_derive(Named)]
pub fn named(i: TokenStream) -> TokenStream {
    let name = i.into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    format!("macro_rules! name_of_{name} {{ () => {{ stringify!({name}) }} }}").parse().unwrap()
}
//@ main.rs: m
#[derive(Debug, Default)]
#[m::unit]
struct A;

#[derive(Clone)]
#[cfg_attr(all(), derive(Debug, PartialEq), repr(C))]
#[m::unit]
#[derive(Copy)]
struct B {}

#[derive(m::Named)]
#[allow(non_camel_case_types)]
struct first;

mod inner {
    #[derive(m::Named)]
    #[allow(non_camel_case_types)]
    pub struct hidden;
    pub fn name() -> &'static str { name_of_hidden!() }
}


fn main() {
    println!("{:?} {:?}", A::default(), A::TEXT);
    let b = B;
    println!("{:?} {} {:?}", b.clone(), b == B, B::TEXT);
    println!("{} {}", name_of_first!(), inner::name());
}
