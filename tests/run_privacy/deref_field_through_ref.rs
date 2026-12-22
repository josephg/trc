mod m { pub struct S { pub t: T } pub struct T { pub(crate) x: u32 } impl S { pub fn new() -> S { S { t: T { x: 1 } } } } }
fn main() { let s = m::S::new(); let r = &&s; let _x = r.t.x; }
