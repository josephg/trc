//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_derive(No)] pub fn no(_: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_attribute] pub fn same(_: TokenStream, item: TokenStream) -> TokenStream { item }
//@ main.rs: m
// Calls of macros that `cfg` leaves out of impls and traits: nobody has to know these macros. Found by cratefuzz.
#[derive(m::No)]
struct S;
macro_rules! two { () => { #[cfg(any())] missing!(); fn b(&self) -> u8 { 3 } } }
impl S { #[cfg(any())] missing!(); fn a(&self) -> u8 { 1 } #[cfg(any())] missing! {} #[cfg(any())] #[m::same] fn a() { missing!(); } }
trait T { #[cfg(any())] #[inline] missing!(); #[allow(unused)] #[cfg(all())] fn b(&self) -> u8 { 2 } }
#[m::same]
impl T for S { #[cfg(any())] missing!(); two!(); }
extern "C" { #[cfg(any())] missing!(); }
fn main() { println!("{} {}", S.a(), S.b()); }
