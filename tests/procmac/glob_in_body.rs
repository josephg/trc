//@ pm.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_attribute]
pub fn function(_: TokenStream, item: TokenStream) -> TokenStream { item }
//@ lib.rs: pm
pub mod prelude { pub use pm::function; pub use crate::wrap; }
#[macro_export]
macro_rules! wrap { ($f:path) => {{ use $f as wrapped; wrapped(4) }}; }
//@ main.rs: lib
// `wrap!` comes through a glob import that is not known when the body is read first, and makes an item. That the body has a glob import itself is no reason to go on without.
use lib::prelude::*;
fn main() {
    mod inner {
        use lib::prelude::*;
        #[function]
        pub fn f(v: usize) -> usize { v * 2 }
    }
    println!("{}", wrap!(inner::f));
}
