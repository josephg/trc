// lifetimes
#![allow(warnings)]
use std::rc::Rc;
fn f<'a, 'b>(v: Rc<&'b u8>, y: &'a u8) -> &'a u8 { *v } //~ ERROR
fn main() {}
