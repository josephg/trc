enum E { A(u8), B }
use E::*;
fn main() { match E::B { A => 1, B => 2 }; }
