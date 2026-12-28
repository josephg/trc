use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, b: D, c: D }
fn main() { let p = P { a: D(1), b: D(2), c: D(3) }; drop(p.b); show!("mid"); let _x = p.a; show!("end"); }
