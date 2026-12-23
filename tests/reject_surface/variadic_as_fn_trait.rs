extern "C" { fn printf(f: *const i8, ...) -> i32; }  fn f<F: Fn()>(_: F) {} fn main() { f(printf); }
