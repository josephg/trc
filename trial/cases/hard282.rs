use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
enum E { A(u8), B(u8), C(D) }
fn f(t: (E, u8)) -> u8 { match t { (E::A(x) | E::B(x), y) if x > y => x, (E::C(d), y) if d.0 == y => 50, (E::A(x), _) => x + 100, _ => 0 } }
fn main() { show!(f((E::A(5), 1)), f((E::B(5), 9)), f((E::A(5), 9))); show!(f((E::C(D(3)), 3))); show!(f((E::C(D(3)), 4))); }
