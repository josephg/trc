//@ a.rs: ; --cfg 'feature="std"'
pub struct Buf<'a> { pub s: &'a str } pub type Ps<'a> = &'a Buf<'a>;
pub trait Pr: Sized { fn parse(i: Ps) -> Option<Self>; fn peek(i: Ps<'_>) -> bool { i.s.is_empty() } }
#[macro_export] macro_rules! kw { ($i:ident) => { #[allow(dead_code)] pub struct $i { pub s: u8 } const _: () = { $crate::kw2!($i); }; } } #[macro_export] macro_rules! kw2 { ($i:ident) => { impl $crate::Pr for $i { fn parse(input: $crate::pp::Pt) -> $crate::pv::Option<$i> { if input.s.len() == 1 { Some($i { s: input.s.as_bytes()[0] }) } else { None } } } } }
pub mod pp { pub use crate::Ps; pub mod in2 { pub type Pt<'a> = &'a crate::Buf<'a>; } pub use in2::Pt; }
pub mod pv { pub use std::option::Option; }
#[derive(Debug)] #[non_exhaustive]
pub enum Er { /** a */ A { x: usize, y: &'static str }, B(u8), /** Returned */ #[cfg(feature = "std")] C(std::io::Error), D(String) }
impl std::fmt::Display for Er { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } }
#[cfg(feature = "std")] impl std::error::Error for Er { fn description(&self) -> &str { "" } }
pub fn f(x: &u8) -> Result<&u8, Er> { Ok(x) }
pub struct By<'a>(pub &'a [u8]); impl<'a> By<'a> { pub const EMPTY: Self = Self(&[7]); } pub trait It { type I; const K: Self::I; } impl<'a> It for By<'a> { type I = &'a u8; const K: &'a u8 = &5; } pub struct Wr<T>(pub T); impl<T: It> Wr<T> { pub fn g(&self, x: T::I) -> T::I { x } }
//@ main.rs: a
// Lifetimes that the text of another crate says: behind a `cfg` of that crate, in a macro's `$crate` path, in constants and associated types of impls without fns.
mod k { a::kw!(a); a::kw!(b); }
fn a<'a>(x: &'a u8) -> Result<&'a u8, Box<dyn std::error::Error + 'a>> { let r = a::f(x)?; Ok(r) }
fn b<'a>(x: &'a u8) -> &'a u8 { match a::f(x) { Ok(r) => r, Err(a::Er::A { y, .. }) => { println!("{y}"); x } Err(_) => x } }
fn c<'a>() -> a::By<'a> { a::By::EMPTY } fn d<'a>(w: &a::Wr<a::By<'a>>, x: &'a u8) -> &'a u8 { w.g(x) } fn e<'a>(x: &a::By<'a>) -> &'a u8 { <a::By<'a> as a::It>::K }
fn main() { assert!(c().0[0] + *d(&a::Wr(a::By(&[])), &1) + *e(&c()) == 13); let x = 1; a(&x).unwrap(); b(&x); use a::Pr; let s = String::from("a"); let b = a::Buf { s: &s }; println!("{}", k::a::parse(&b).unwrap().s + k::b::parse(&b).unwrap().s); }
//@ expected
194
