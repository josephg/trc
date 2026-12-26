// lifetime
#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn c<'a>(x: &'a String) -> Result<(), &'static str> { chk(x)?; Ok(()) } //~ ERROR
fn main() {}
