mod m { struct P; pub struct S; impl S { pub fn f(&self) -> P { P } } }
fn main() { m::S.f(); }
