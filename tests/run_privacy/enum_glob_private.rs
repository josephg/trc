mod m { enum E { A } pub use self::E::*; pub fn f(){ let _ = E::A; } }
fn main() { m::f(); }
