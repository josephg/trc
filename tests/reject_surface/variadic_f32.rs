extern "C" { fn printf(f: *const i8, ...) -> i32; }  fn main() { unsafe { printf(std::ptr::null(), 1.0f32); } }
