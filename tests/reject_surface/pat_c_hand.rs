struct S { a: u8 }
impl PartialEq for S { fn eq(&self, _: &S) -> bool { true } }
const K: S = S { a: 1 };
fn main() { match (S { a: 2 }) { K => (), _ => () } }
