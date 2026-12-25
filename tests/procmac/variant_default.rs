//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;

#[proc_macro_derive(Ser, attributes(ser))]
pub fn derive_ser(_: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_derive(De, attributes(ser))]
pub fn de(_: TokenStream) -> TokenStream { TokenStream::new() }
// As `typetag::serde`: an attribute macro that has the name of a helper.
#[proc_macro_attribute]
pub fn ser(_: TokenStream, item: TokenStream) -> TokenStream { item }
#[proc_macro_attribute]
pub fn derive(args: TokenStream, item: TokenStream) -> TokenStream {
    let args: String = args.to_string().split(',').filter(|a| !a.contains('!')).collect::<Vec<_>>().join(",");
    format!("#[::core::prelude::v1::derive({args})] {item}").parse().unwrap()
}
//@ main.rs: m
use m::{De, Ser};

/// Order for buckets in a bucket aggregation.
#[derive(Clone, Copy, Debug, PartialEq, Ser, De, Default)]
pub enum Order {
    /// Asc order
    #[ser(rename = "asc")]
    Asc,
    /// Desc order
    #[ser(rename = "desc")]
    #[default]
    Desc,
}

#[derive(Clone, Debug, PartialEq)]
/// Order property by which to apply the order
#[derive(Default)]
pub enum OrderTarget {
    /// The key of the bucket
    Key,
    /// The doc count of the bucket
    #[default]
    Count,
    Sub(String),
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Custom { pub target: OrderTarget, pub order: Order }

mod other {
    use m::derive;
    macro_rules! Mine { ($($t:tt)*) => {} }
    use Mine;
    #[repr(C)]
    #[derive(Copy, Clone, Debug, Mine!)]
    #[cfg_attr(all(), derive(PartialEq))]
    pub enum E { A = 0, B = 1 }
}

fn main() {
    println!("{:?} {:?}", Custom::default(), other::E::A == other::E::B);
    let _ = (Order::Asc, OrderTarget::Key, OrderTarget::Sub(String::new()));
}
