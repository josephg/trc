use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut o = Some(D(1)); match o { Some(ref d) => show!(d.0), None => {} } o = None; show!("none"); if let Some(d) = o { show!(d.0); } show!("end"); }
