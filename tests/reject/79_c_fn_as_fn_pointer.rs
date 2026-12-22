extern "C" fn f(a: i32) -> i32 { a }
fn main() { let p: fn(i32) -> i32 = f; p(1); }
