use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let d = D(1); let n = { let e = d; e.0 } + { let f = D(2); f.0 }; show!(n); let t = (D(3), { show!("mid"); D(4) }, 5); let (_, x, _) = t; show!(x.0); }
