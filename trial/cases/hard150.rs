use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn bad() -> D { panic!("no") }
fn two(a: D, b: D) { show!(a.0, b.0); }
fn main() { let x = D(1); two(x, bad()); }
