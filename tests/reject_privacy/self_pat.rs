mod m { pub struct S(u32); }
impl m::S { fn g(self) { let Self(_x) = self; } }
fn main() { }
