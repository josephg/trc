#![allow(warnings)]
pub fn chk<'a>(x: &'a String) -> Result<u8, &'a str> { Ok(1) } pub struct Er<'a>(&'a str); impl<'a> From<&'a str> for Er<'a> { fn from(s: &'a str) -> Self { Er(s) } }
fn d<'a>() -> Result<u8, Box<dyn std::error::Error + 'a>> { let s = String::new(); Ok(chk(&s)?) }
fn f() -> Result<(), String> { let s = String::new(); chk(&s)?; Ok(()) }
fn g<'a>(s: &'a String) -> Result<u8, &'a str> { let n = chk(s)?; chk(s)?; Ok(n) }
fn h<'a>(s: &'a String, t: &String) -> Result<u8, &'a str> { chk(t).ok(); let l = String::new(); let q = chk(&l).is_ok(); chk(s)?; Ok(1) }
fn i<'a>(s: &'a String) -> Result<u8, Er<'a>> { Ok(chk(s)? + chk(s)?) }
fn j<'a>(v: &mut Vec<u8>, s: &'a String) -> Result<u8, &'a str> { let r = &v; chk(s)?; let n = r.len(); v.push(1); chk(s)?; Ok(1) }
fn n() -> Result<(), String> { let s = String::new(); let c = || -> Result<u8, &str> { chk(&s)?; Ok(1) }; c()?; Ok(()) }
fn main() {}
