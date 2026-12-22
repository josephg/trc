// A `use` in a body that brings a macro that makes items.
#![allow(dead_code)]
mod q { macro_rules! s { () => { fn g() -> u8 { 1 } } } pub(crate) use s; #[macro_export] macro_rules! e { ($n:ident $e:expr) => { const $n: u8 = $e; } } pub use crate::e as f; }
mod r { macro_rules! sub { ($s:path: $($p:path),+) => { const _: () = { $({ trait I: $p {} impl<T: $s> I for T {} })+ }; } } pub(crate) use sub; }
macro_rules! sup { ($s:path: $($p:path),+) => { $(r::sub!($p: $s);)+ } }
fn a() -> u8 { use q::s; s!(); g() }
fn b() -> u8 { use crate::q::s as t; { t!(); g() + 1 } }
fn c() -> u8 { use crate::q::*; s!(); f!(X 2); X + g() }
fn d() -> u8 { use {crate::e as x, self::q::{f}}; f!(A 3); { x!(B 4); A * B } }
fn late() -> u8 { use l::m; m!(); h() }
macro_rules! modl { () => { mod l { macro_rules! m { () => { fn h() -> u8 { 9 } } } pub(crate) use m; } } } modl!{}
fn inner() -> u8 { mod n { pub mod o { macro_rules! w { () => { 5 } } pub(crate) use w; } pub(crate) use o::w as v; } use n::v; v!() }
fn main() {
    use r::sub; trait A: Copy {} trait B: Copy {} sup!(Copy: A, B); sub!(A: Copy); sub!(B: Clone, Copy);
    assert!(a() == 1 && b() == 2 && c() == 3 && d() == 12 && late() == 9 && inner() == 5);
}
