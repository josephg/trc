mod m { struct P; pub enum E { A(P), B } pub fn f() -> E { E::A(P) } pub fn g() -> E { E::B } }
fn main() { m::g(); if let m::E::A(_x) = m::f() {} }
