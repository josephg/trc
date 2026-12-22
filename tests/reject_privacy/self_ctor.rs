mod m { pub struct S(u32); impl S { pub fn v(&self) -> u32 { self.0 } } }
impl m::S { fn mk() -> Self { Self(1) } }
fn main() { m::S::mk().v(); }
