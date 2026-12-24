#![feature(rustc_attrs)]
#[rustc_dyn_incompatible_trait]
pub trait X<T> {}
fn f(_: &dyn X<u8>) {} //~ ERROR
fn main() {}
