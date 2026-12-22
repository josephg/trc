mod m { struct P(u32); pub static S: P = P(1); pub fn f() -> u32 { S.0 } }
fn main() { let _ = &m::S; m::f(); }
