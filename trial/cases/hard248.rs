use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let b = Box::new((D(1), D(2))); let x = b.0; show!(x.0); let c = Box::new(D(3)); let d = *c; show!(d.0); let mut e = Box::new(D(4)); drop(*e); *e = D(5); show!(e.0); }
