fn f(a: i32) {}
fn main() { let p: extern "C" fn(i32) = f; p(1); }
