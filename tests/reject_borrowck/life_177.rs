// lifetimes
#![allow(warnings)]
fn f(a: &u8, b: &str, c: Option<u8>) -> Result<&'static u8, &'static str> {     match c {         Some(_) => Ok(a),         _ => Err("x"),     } } //~ ERROR
fn g(a: &u8, c: bool) -> &'static u8 {     if c {         a     } else {         &3     } }
fn main() {}
