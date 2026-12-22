mod m { pub struct S { b: u32 } pub struct T { pub s: S } impl T { pub fn new() -> T { T { s: S { b: 2 } } } } }
fn main() { let _x = m::T::new().s.b; }
