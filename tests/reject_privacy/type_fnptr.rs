mod m { struct P; pub fn f() -> fn(P) { g } fn g(_p: P) {} }
fn main() { m::f(); }
