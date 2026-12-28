use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
enum E { Two(D, D), One(D), None }
fn f(e: E, o: Option<u8>) -> Option<u8> { let e = e; match e { E::Two(a, _) => { let n = o?; show!("a", a.0); Some(n) } E::One(d) => { let n = o?; Some(d.0 + n) } E::None => o } }
fn main() { show!(f(E::Two(D(1), D(2)), None)); show!(f(E::Two(D(1), D(2)), Some(1))); show!(f(E::One(D(3)), None)); show!(f(E::One(D(3)), Some(4))); show!(f(E::None, None)); }
