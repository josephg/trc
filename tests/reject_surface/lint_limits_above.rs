#![deny(unused_comparisons)]
fn main() {
    let u = 42u8;
    let _ = u > 255; //~ ERROR
}
