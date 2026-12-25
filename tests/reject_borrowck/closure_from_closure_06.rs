// E0373
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn l() { let c = async { let n = 1; let d = || n; d() }; let e = async { let n = 1; || n }; } //~ ERROR
fn main() {}
