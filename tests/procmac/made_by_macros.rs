// only as a crate of macros
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
macro_rules! number { ($($name:ident = $n:literal),*) => { $(#[proc_macro] pub fn $name(_: TokenStream) -> TokenStream { $n.parse().unwrap() })* } }
number!(zero = "0", one = "1", two = "2", three = "3", four = "4", five = "5", six = "6", seven = "7", eight = "8", nine = "9");
macro_rules! more { ($name:ident $f:ident $($t:tt)*) => { #[proc_macro_derive($name)] pub fn $f(_: TokenStream) -> TokenStream { stringify!($($t)*).parse().unwrap() } } }
more!(A a fn fa() -> u8 { 10 }); more!(C c fn fc() -> u8 { 12 }); more!(B b fn fb() -> u8 { 11 });
//@ main.rs: m
#[derive(m::B)] struct _X;
#[derive(m::A, m::C)] struct _Y;
fn main() { println!("{} {} {} {} {}", m::zero!(), m::nine!(), m::five!(), m::two!(), fa() + fb() * fc()); }
