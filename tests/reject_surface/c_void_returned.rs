#![deny(c_void_returns)]
extern "C" { fn f() -> std::ffi::c_void; }
fn main() {}
