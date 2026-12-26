// E0373
#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn m() -> Result<(), &'static str> { let s = String::new(); let c = || -> Result<u8, &str> { chk(&s)?; Ok(1) }; c()?; Ok(()) } //~ ERROR
fn main() {}
