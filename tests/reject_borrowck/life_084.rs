// E0310
#![allow(warnings)]
trait U {}
fn n<F: U + 'static>(f: F) {}
fn g<F: U + Send>(f: F) { n(f) } //~ ERROR
fn main() {}
