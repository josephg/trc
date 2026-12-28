use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut o = Some(D(1)); if let Some(d) = &mut o { d.0 = 2 } let t = o.take(); show!(o.is_none()); o = Some(D(3)); show!("set"); if let Some(D(n)) = t { show!(n) } o = None; show!("none", o.is_none()); }
