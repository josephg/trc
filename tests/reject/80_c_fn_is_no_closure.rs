extern "C" fn f(a: i32) -> i32 { a }
fn g<F: Fn(i32) -> i32>(f: F) -> i32 { f(1) }
fn main() { g(f); }
