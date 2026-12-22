extern "C" fn f(a: i32) {}
fn main() { let p: extern "C" fn(i64) = f; p(1); }
