// The fields of a struct pattern are read before macros are called.
macro_rules! rest { () => { .. } }
struct S { a: i32, b: i32 }
fn main() { let S { a, rest!() } = S { a: 1, b: 2 }; }
