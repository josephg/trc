use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let f = |n: u8| loop { let d = D(n); match d.0 { 1 => break d, _ => return D(100) } }; show!(f(1).0); show!(f(2).0); }
