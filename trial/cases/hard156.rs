use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn mk(n: u8) -> D { show!("make", n); D(n) }
fn main() { mk(1); mk(2).0; (mk(3), 4).1; { mk(5) }; show!("end"); }
