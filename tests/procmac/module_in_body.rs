//@ pm.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_attribute]
pub fn module(_: TokenStream, item: TokenStream) -> TokenStream { item }
#[proc_macro_attribute]
pub fn function(_: TokenStream, item: TokenStream) -> TokenStream { item }
//@ lib.rs: pm
pub mod prelude { pub use pm::{function, module}; }
#[macro_export]
macro_rules! wrap { ($m:path) => { || { use $m as wrapped; wrapped::f(4) } }; }
//@ main.rs: lib
// The `use` of `wrap!` in the body of `main` is known while the body is read: the module there does not wait for it, which would be until nothing else is left to do.
use lib::prelude::*;
fn main() {
    use lib::wrap;
    #[module]
    mod inner {
        use super::*;
        #[function]
        pub fn f(v: usize) -> usize { v * 2 }
    }
    println!("{}", wrap!(inner)());
}
