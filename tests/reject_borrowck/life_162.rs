// lifetimes
#![allow(warnings)]
pub trait T {
fn a<'x>(self: &'x Self, f: &u32) -> &u32; } pub struct S;
impl T for S {
fn a<'x>(self: &'x Self, f: &u32) -> &u32 { f } } //~ ERROR
fn main() {}
