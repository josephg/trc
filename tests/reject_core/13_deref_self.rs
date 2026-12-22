use std::ops::Deref;
struct S;
impl Deref for S { type Target = S; fn deref(&self) -> &S { self } }
fn main() { S.nothing(); }
