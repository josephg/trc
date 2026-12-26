//! An impl without anything in it, for a type whose bound does not hold.
struct Only<T: Copy>(T);
impl Only<String> {}
fn main() {}
