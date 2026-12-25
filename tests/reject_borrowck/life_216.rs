// E0491
#![allow(warnings)]
pub trait T1<'a> { type O; }
impl<'a, 'b> T1<'a> for &'b u8 { type O = &'a &'b u8; } //~ ERROR
fn main() {}
