mod m { struct P; static S: P = P; pub fn f() -> &'static P { &S } }
fn main() { m::f(); }
