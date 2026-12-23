extern "C" { fn printf(f: *const i8, ...) -> i32; }  fn f() {} fn main() { unsafe { printf(std::ptr::null(), f); } }
