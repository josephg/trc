// E0700
#![allow(warnings)]
pub async
fn g(x: &u32) ->
impl Copy { x } //~ ERROR
fn main() {}
