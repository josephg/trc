mod m { pub fn g() { super::super::f(); } }
fn f() {}
fn main() { m::g(); }
