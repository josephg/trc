//! Imports of names that mean the same without them.
#![deny(redundant_imports)]
#![allow(dead_code, unused_imports)]
use std::primitive::u8; //~ ERROR the item `u8` is imported redundantly
struct S;
mod other { pub struct T; pub struct S; pub fn f() {} }
use other::T;
use other::f;
fn same() {
    use crate::T; //~ ERROR the item `T` is imported redundantly
    let _ = T;
}
fn own() {
    use other::S;
    let _ = S;
}
fn renamed() {
    use other::T as U;
    let _ = U;
}
fn prelude() {
    use std::string::String; //~ ERROR the item `String` is imported redundantly
    let _ = String::new();
}
mod inner {
    use std::fmt;
    use super::T;
    pub fn g(_: T, _: &dyn fmt::Debug) {}
}
fn main() {
    let _: u8 = 1;
    f();
}
