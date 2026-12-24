struct S<const N: u8 = { 255 + 1 }>; //~ ERROR overflow
fn main() {}
