use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut o = Some(D(1)); for i in 0..3 { if let Some(d) = o { show!(i, d.0); o = if i == 0 { Some(D(5)) } else { None }; } else { o = None; } } show!("end"); }
