pub trait T { type A; }
mod m { struct P; impl super::T for u8 { type A = P; } }
fn main() {}
