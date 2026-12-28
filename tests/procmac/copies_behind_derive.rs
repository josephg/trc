//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
/// The item twice, of which `cfg` leaves out the first one.
#[proc_macro_attribute] pub fn twice(_: TokenStream, item: TokenStream) -> TokenStream {
    let item = item.to_string();
    format!("#[cfg(any())] {item} #[cfg(not(any()))] {item}").parse().unwrap()
}
#[proc_macro_derive(Named)] pub fn named(item: TokenStream) -> TokenStream {
    let name = item.into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    format!("impl {name} {{ const NAME: &'static str = \"{name}\"; }}").parse().unwrap()
}
//@ main.rs: m
// A `derive` in front of a macro that gives several copies of the item: it is for the one that stays.
#[derive(Debug, Default, m::Named)]
#[m::twice]
struct First { a: u8, #[cfg(any())] b: Missing }
#[m::twice]
#[derive(Debug)]
enum Second { X(First) }
mod inner {
    #[derive(Clone, PartialEq)]
    #[m::twice]
    #[derive(Debug)]
    pub struct Third(pub u8);
}
fn main() { println!("{:?} {:?} {} {}", Second::X(First::default()), inner::Third(1).clone(), inner::Third(2) == inner::Third(2), First::NAME); }
