// E0515
#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn e() -> Option<&'static u8> { let v = vec![1]; let x = v.iter().next(); Some(x?) } //~ ERROR
fn main() {}
