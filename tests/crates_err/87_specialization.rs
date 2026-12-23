// E0119: the crate that specializes needs the feature
//@ a.rs
#![feature(min_specialization)]
pub trait T { fn f(&self); }
impl<X> T for X { default fn f(&self) {} }
//@ main.rs: a
struct S;
impl a::T for S { fn f(&self) {} } //~
fn main() {}
