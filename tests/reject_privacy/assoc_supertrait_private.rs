mod m { trait P { fn p(&self) {} } pub trait T: P {} impl P for u8 {} impl T for u8 {} }
use m::T;
fn main() { 1u8.p(); }
