struct W { a: i32, b: Option<i32> }
fn main() { let v = [(1, Some(2)), (3, None)]; for &(a, Some(b)) in &v { } }
