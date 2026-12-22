mod m { struct P; pub trait T { fn f(&self) -> P { P } } impl T for u8 {} }
use m::T;
fn main() { 1u8.f(); }
