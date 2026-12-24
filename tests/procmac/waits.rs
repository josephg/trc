//@ m.rs
extern crate proc_macro;
use proc_macro::*;
// Names that the language uses as well, as `rustversion` has them.
#[proc_macro_attribute]
pub fn must_use(_: TokenStream, i: TokenStream) -> TokenStream { i }
#[proc_macro_attribute]
pub fn any(_: TokenStream, i: TokenStream) -> TokenStream { i }
#[proc_macro_derive(Name)]
pub fn name(i: TokenStream) -> TokenStream {
    let n = i.into_iter().filter(|t| matches!(t, TokenTree::Ident(_))).nth(1).unwrap();
    format!("impl {n} {{ fn name() -> &'static str {{ \"{n}\" }} }}").parse().unwrap()
}
//@ cut.rs: m
#![cfg(any(target_os = "plan9", target_os = "none"))]
pub mod x {}
pub fn f() {}
//@ main.rs: m cut
extern crate cut;
use m::Name;
// `slice!` before a fragment is a word here, not a call.
macro_rules! slice { ($n:ident) => { pub fn $n() -> u8 { 40 } } }
macro_rules! fill { (slice! $t:ty, $n:ident) => { slice!($n); pub fn size() -> usize { std::mem::size_of::<$t>() } } }
macro_rules! each { ($($t:ty)*) => { $(fill!(slice! $t, forty);)* } }
each!(u32);
// Attributes that may be macros: in what a macro makes in an impl or a trait, and before a module.
macro_rules! fns { ($($n:ident)*) => { $(#[must_use] #[inline] pub fn $n() -> u8 { 5 })* } }
macro_rules! sigs { ($($n:ident)*) => { $(#[must_use] fn $n() -> u8;)* } }
pub struct A;
impl A { fns!(a b); }
pub trait T { sigs!(x y); }
impl T for A { fn x() -> u8 { 1 } fn y() -> u8 { 2 } }
#[must_use]
pub mod inner { pub struct S(pub u8); pub mod more { #[must_use] pub fn g() -> u8 { 4 } } pub fn h() -> u8 { 5 } }
// Items in the bodies of more than one method, the first of which wait for a macro.
struct B;
impl B {
    fn first(&self) -> &'static str { #[derive(Name)] enum One { #[allow(dead_code)] X } One::name() }
    fn second(&self) -> u8 { enum Two { Y = 9 } Two::Y as u8 }
    fn third(&self) -> &'static str { #[derive(Name)] struct Three; const N: u8 = 3; if N == 3 { Three::name() } else { "" } }
}
fn main() {
    println!("{} {}", forty(), size());
    println!("{} {}", A::a() + A::b(), A::x() + A::y());
    println!("{}", inner::S(1).0 + inner::more::g() + inner::h());
    println!("{} {} {}", B.first(), B.second(), B.third());
}
