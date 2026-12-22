mod m { pub struct S<T>(pub T); impl S<u32> { fn f(&self) {} } impl S<u8> { pub fn f(&self) {} } }
fn main() { m::S(1u8).f(); m::S(1u32).f(); }
