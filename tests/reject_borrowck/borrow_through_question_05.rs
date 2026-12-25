// E0515
#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn l() { let c = |s: String| -> Result<u8, &str> { chk(&s)?; Ok(1) }; } //~ ERROR
fn main() {}
