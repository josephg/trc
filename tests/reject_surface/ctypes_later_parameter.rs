#![deny(improper_ctypes)]
extern "C" { fn f(a: i32, b: *const u8, c: String); } //~ ERROR
extern "C" { fn g(a: i32, b: String, c: u8); } //~ ERROR
fn main() { let _ = (f as usize, g as usize); }
