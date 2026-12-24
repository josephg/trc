// ours only
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn bang(i: TokenStream) -> TokenStream { i }
#[proc_macro_derive(Test)]
pub fn derive(_: TokenStream) -> TokenStream { "fn f(s: &S) -> u8 { s.x }".parse().unwrap() }
#[proc_macro_attribute]
pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ n.rs: m
pub struct First;
pub use m::Test as Renamed;
#[macro_export]
macro_rules! outer {
    ($name:ident) => {
        #[macro_export]
        macro_rules! inner { ($b:ident) => { $b!($name); } }
    }
}
outer!(First);
//@ main.rs: m n
#![feature(decl_macro)]
use m::bang;
use n::First;
#[derive(Clone, Copy)]
struct Second;
macro all() {
    #[derive(m::Test)]
    struct S { x: u8 }
    #[m::same]
    struct S2 { x: u8 }
    pub fn g() -> u8 { f(&S { x: 1 }) + S2 { x: 2 }.x }
}
all!();
mod other {
    #[derive(n::Renamed)]
    pub struct S { pub x: u8 }
    pub fn h() -> u8 { f(&S { x: 4 }) }
}
fn main() { n::inner!(bang); n::outer!(Second); inner!(bang); println!("{} {}", g(), other::h()); }
