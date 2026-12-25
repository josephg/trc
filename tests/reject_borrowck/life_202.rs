// lifetimes
#![allow(warnings)]
pub async
fn g(x: &u32) -> &'static u32 { h().await; x } async //~ ERROR
fn h() {}
fn main() {}
