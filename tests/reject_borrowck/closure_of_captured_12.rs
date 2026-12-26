// E0505
#![allow(warnings)]
fn g1(v: Vec<u8>) { let c = || || v.len(); let d = c(); drop(v); d(); } //~ ERROR
fn main() {}
