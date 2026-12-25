// lifetimes
#![allow(warnings)]
use std::collections::HashMap;
fn f<'a, 'b>(m: &mut HashMap<&'a str, u8>, k: &'b str) { m.insert(k, 1); } //~ ERROR
fn main() {}
