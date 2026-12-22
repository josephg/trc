mod m { pub struct S(u32); }
impl m::S { fn g() { let _f = Self; } }
fn main() { }
