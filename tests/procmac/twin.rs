//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn inline(_: TokenStream, _: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_attribute]
pub fn repr(_: TokenStream, _: TokenStream) -> TokenStream { TokenStream::new() }
//@ main.rs: m
// Not imported, the names are those of the builtin attributes.
#[inline] fn f() -> u8 { 1 }
#[repr(u8)] #[derive(Clone, Copy)] enum E { A = 3 }
trait T { #[inline] fn t(&self) -> u8 { 5 } }
struct S; impl S { #[inline(always)] #[track_caller] fn g(&self) -> u32 { 7 } } impl T for S {}
#[m::inline] fn gone() {}
fn main() { println!("{} {} {} {}", f(), E::A as u8, S.g(), S.t()); }
