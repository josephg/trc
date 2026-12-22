pub trait T { fn t(&self) -> u32; }
mod m { struct P; impl super::T for P { fn t(&self) -> u32 { 4 } } use super::T; pub fn f() -> u32 { P.t() } }
fn main() { m::f(); }
