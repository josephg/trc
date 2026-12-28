use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let [a, _, c] = [D(1), D(2), D(3)]; show!("bound"); drop(c); show!(a.0); }
