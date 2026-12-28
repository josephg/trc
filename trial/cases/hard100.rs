use lab::*; enum E { A(u8), B(u8, u8), C }
fn f(e: E) -> u8 { match e { E::A(x) | E::B(_, x) => x, E::C => 0 } }
fn main() { show!(f(E::A(1)), f(E::B(2, 3)), f(E::C)); }
