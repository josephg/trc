fn main() { let p: extern "C" fn(i32) -> i32 = |a| a; p(1); }
