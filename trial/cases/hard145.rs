use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct O { a: D, b: D } impl Drop for O { fn drop(&mut self) { show!("outer", self.a.0); self.a = D(7); } }
fn main() { let _o = O { a: D(1), b: D(2) }; show!("end"); }
