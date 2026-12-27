// The values of a tuple pattern are read from memory here, so nothing knows them.
#![allow(dead_code)]
fn show(_: u8) {}
fn main() {
    let (_lo, hi) = (u8::MIN, u8::MAX);
    show(hi + 1); //~ ERROR this arithmetic operation will overflow
}
