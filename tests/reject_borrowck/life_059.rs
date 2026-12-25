// lifetimes
#![allow(warnings)]
use std::borrow::Cow;
fn f<'a, 'b>(x: &'a str, y: &'b str) -> Cow<'a, str> { Cow::Borrowed(y) } //~ ERROR
fn main() {}
