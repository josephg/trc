// lifetimes
#![allow(warnings)]
pub async
fn g<'a, 'b>(v: &mut Vec<&'a u32>, y: &'b u32) { v.push(y); h().await; } async //~ ERROR
fn h() {}
fn main() {}
