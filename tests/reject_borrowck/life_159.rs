// lifetimes
#![allow(warnings)]
use std::pin::Pin; pub struct S;
impl S {
fn a(self: Pin<&S>, f: &S) -> &S { f } } //~ ERROR
fn main() {}
