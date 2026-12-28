use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
enum E { A(D), B(u8, D), C }
fn f(e: E, n: u8) -> u8 { match e { E::A(d) | E::B(_, d) if d.0 > n => { show!("take"); d.0 } E::B(x, _) => x, _ => 0 } }
fn main() { show!(f(E::A(D(5)), 3)); show!(f(E::A(D(2)), 3)); show!(f(E::B(7, D(1)), 3)); show!(f(E::C, 1)); }
