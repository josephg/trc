use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn ok(&self) -> bool { self.0 > 1 } }
fn main() { if D(2).ok() { show!("yes") } if !D(1).ok() && D(3).ok() || D(4).ok() { show!("two") } let mut n = 3; while D(n).ok() { show!("body"); n -= 1 } let b = D(5).ok() && { let _x = D(6); true }; show!(b); }
