// E0515
#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn b<'a>() -> Result<u8, Er<'a>> { let s = String::new(); let n = chk(&s)?; Ok(n) } //~ ERROR
fn main() {}
