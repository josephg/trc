mod m { struct P; pub struct S { pub p: P } impl S { pub fn new() -> S { S { p: P } } } }
fn main() { let s = m::S::new(); let _p = &s.p; }
