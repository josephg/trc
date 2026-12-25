// As macro_rules_attribute: an attribute macro named `derive` makes calls of macro_rules and a derive with a helper.
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;

#[proc_macro_derive(Custom, attributes(custom))]
pub fn custom(_: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_attribute]
pub fn derive(args: TokenStream, item: TokenStream) -> TokenStream {
    let args = args.to_string();
    let (banged, plain): (Vec<_>, Vec<_>) = args.split(',').map(|a| a.trim()).partition(|a| a.ends_with('!'));
    let mut all = String::new();
    for a in banged { all += &format!("{a} {{ {item} }}\n"); }
    all += &format!("#[::core::prelude::v1::derive({}, ::m::Custom,)] {item}", plain.join(","));
    all.parse().unwrap()
}
//@ main.rs: m
mod macros {
    macro_rules! First {
        ($(#[$a:meta])+ $v:vis enum $n:ident { $($b:tt)* }) => { $crate::macros::First!(enum $n { $($b)* }); };
        (enum $n:ident { #[custom(default)] $x:ident $(= $d:expr)?, $($r:tt)* }) => { impl $n { pub const fn first() -> Self { Self::$x } } };
        (enum $n:ident { #[$o:meta] $($r:tt)* }) => { $crate::macros::First!(enum $n { $($r)* }); };
        (enum $n:ident { $x:ident $(= $d:expr)?, $($r:tt)* }) => { $crate::macros::First!(enum $n { $($r)* }); };
    }
    pub(crate) use First;
}
pub(crate) use macros::First;

mod vertex {
    use m::derive;
    use crate::First;
    /// One
    #[repr(C)]
    #[derive(Copy, Clone, Debug, First!, Hash, Eq, PartialEq)]
    #[cfg_attr(any(), derive(Serialize))]
    pub enum Mode {
        /// A
        A = 0,
        /// B
        #[custom(default)]
        B = 1,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Plain { pub a: u8 }
}
pub use vertex::*;

fn main() {
    println!("{:?} {:?} {:?}", Mode::first(), Mode::A == Mode::B, Plain { a: 1 });
}
