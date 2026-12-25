// lifetimes
#![allow(warnings)]
pub struct E<'a, 'b: 'a>(Option<&'a &'b ()>);
impl<'a, 'b> E<'a, 'b> { const I: fn(&'b u32) -> &'a u32 = { |u| u }; }
fn f<'a, 'b>(b: &'b u32) -> &'a u32 { <E>::I(b) } //~ ERROR
fn main() {}
