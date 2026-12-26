// A foreign macro `test` that the program has does not hide `#[test]` in a crate that never heard of it (rustix with
// tokio): what that crate tests is not there, with macros that only its own tests know.
//@ m.rs
extern crate proc_macro; use proc_macro::*;
#[proc_macro_attribute] pub fn test(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ k.rs
use std::collections::*; use inner::*;
pub fn seven() -> u8 { 7 }
pub fn of<T: Default>() -> T { T::default() }
macro_rules! makes { () => { fn made() -> u8 { 1 } }; }
pub fn one() -> u8 { makes!(); made() }
#[test] fn uses() { makes!(); only_with_tests!(u8); }
#[test] fn sizes() { no_such_macro!(u8, u8); }
pub mod inner { #[test] #[ignore] fn more() -> NoSuchType { nor_this!() } pub fn map() -> usize { BTreeMap::<u8, u8>::new().len() } use std::collections::BTreeMap; pub fn eight() -> u8 { super::seven() + 1 } }
//@ main.rs: m k
#[m::test] fn mine() -> u8 { k::seven() }
fn main() { println!("{} {} {} {}", k::one(), mine(), k::inner::eight(), k::of::<u8>()); }
