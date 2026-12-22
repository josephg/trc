mod m { struct P; pub type A = P; pub fn mk() {} }
fn f(_: &m::A) {}
fn main() { }
