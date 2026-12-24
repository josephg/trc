#![deny(dead_code)]
fn f() { g() }
fn g() { f() }
fn main() {}
