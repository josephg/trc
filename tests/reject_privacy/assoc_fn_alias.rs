mod m { pub struct S; impl S { fn f() {} } }
type A = m::S;
fn main() { A::f(); }
