// What only macros name or make is not dead: variants in their arguments that are fns too, a type with the name of one in another macro.
//@ a.rs:
#![deny(dead_code)]
macro_rules! codes {
    (pub enum $e:ident { $( $(#[$custom:ident])? $n:ident $(($t:ty))? : $l:literal, )* }) => {
        pub enum $e { $($n $(($t))?),* }
        impl $e { pub fn code(&self) -> u8 { match self { $( $e::$n { .. } => codes!(@one $l $n $($custom)?), )* } } }
    };
    (@one $l:literal $n:ident custom) => { crate::hidden::encoders::$n() };
    (@one $l:literal $n:ident) => { $l };
}
#[allow(non_camel_case_types)]
pub mod codes { codes! { pub enum Code { #[custom] fence(Option<u8>) : 1, plain : 2, #[custom] last : 3, } } }
mod hidden { pub(crate) mod encoders { pub(crate) fn fence() -> u8 { 10 } pub(crate) fn last() -> u8 { 30 } } }
macro_rules! words { ($($l:literal pub struct $n:ident)*) => { $(pub struct $n;)* } }
macro_rules! item { ($($t:tt)*) => { $($t)* } }
pub mod token { words! { "a" pub struct Abstract "macro" pub struct Macro "z" pub struct Zed } }
mod mac {
    item! { /// Doc
        pub struct Macro { pub a: u8, } }
    impl Macro { pub fn body(&self) -> u8 { self.a } }
}
#[cfg(any(not(feature = "full"), feature = "derive"))]
pub use crate::mac::Macro;
//@ main.rs: a io
use a::codes::Code;
fn main() { for c in [Code::fence(None), Code::plain, Code::last] { io::n(c.code() as i64); } io::n(a::Macro { a: 4 }.body() as i64); }
//@ expected
10
2
30
4
