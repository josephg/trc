// A macro includes a file, and only a constant in that has a foreign macro, below others (shadow-rs in starship).
//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn joined(input: TokenStream) -> TokenStream {
    let mut input = input.into_iter();
    input.next();
    let rest: TokenStream = input.skip(1).collect();
    format!("{{ const L: &[&str] = &[{rest}]; L[1] }}").parse().unwrap()
}
//@ f.rs: m
pub mod pmr { pub use m::joined; pub struct AssertStr { pub x: &'static str } }
pub use pmr as hidden;
#[macro_export] macro_rules! str_const { ($e:expr) => { const { $crate::pmr::AssertStr { x: $e }.x } }; }
#[macro_export] macro_rules! formatcp { ($f:expr $( $(, $e:expr )+ )? $(,)?) => ( $crate::str_const! {{ use $crate::hidden; $crate::pmr::joined!( ($f) $(, $($e,)+)? ) }} ); }
//@ mod inc.rs
pub const A: &str = "a";
pub const B: &str = "b";
#[allow(dead_code)]
pub const V: &str = f::formatcp!(r#"{}
{}"#, A, B
);
pub fn show() -> &'static str { V }
//@ main.rs: f
macro_rules! shadow { ($m:ident) => { #[doc = r#"x"#] pub mod $m { include!("inc.rs"); } }; }
shadow!(build);
use build as b;
fn main() { println!("{} {}", b::V, b::show()); }
