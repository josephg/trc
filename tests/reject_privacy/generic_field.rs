mod m { pub struct S<T> { t: T } impl<T> S<T> { pub fn new(t: T) -> S<T> { S { t } } } }
fn main() { let s = m::S::new(1u32); let _x = s.t; }
