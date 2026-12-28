use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(_a: D, _: D, (b, _): (D, D)) { let _c = D(9); show!(b.0); }
fn main() { f(D(1), D(2), (D(3), D(4))); show!("end"); }
