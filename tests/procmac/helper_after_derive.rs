// As `derive_where`: an attribute macro puts a derive before itself whose helper has its own name, and another attribute macro behind.
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;

#[proc_macro_attribute]
pub fn given(args: TokenStream, item: TokenStream) -> TokenStream {
    format!("#[derive(m::Given)] #[given({args})] #[m::seen] {item}").parse().unwrap()
}

#[proc_macro_derive(Given, attributes(given))]
pub fn derive_given(item: TokenStream) -> TokenStream {
    let text = item.to_string();
    let name = text.split("struct ").nth(1).unwrap().trim_end_matches(';').trim().to_string();
    format!("impl {name} {{ pub fn given(&self) -> usize {{ {} }} }}", text.matches("given").count()).parse().unwrap()
}

#[proc_macro_attribute]
pub fn seen(_: TokenStream, item: TokenStream) -> TokenStream {
    item
}
//@ main.rs: m
use m::given;

#[derive(Clone)]
#[given(one)]
struct A;

#[given(two)]
#[derive(Debug)]
struct B;

mod inner {
    #[m::seen]
    #[derive(m::Given, Clone)]
    #[given(three)]
    pub struct C;
}

fn main() {
    println!("{} {} {:?} {}", A.clone().given(), B.given(), B, inner::C.clone().given());
}
