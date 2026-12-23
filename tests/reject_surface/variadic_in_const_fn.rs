extern "C" { fn printf(f: *const i8, ...) -> i32; }  const fn f() { unsafe { printf(std::ptr::null(), 1); } } fn main() { f(); }
