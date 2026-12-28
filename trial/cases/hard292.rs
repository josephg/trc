use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut d = D(1); let f = move || { let e = d; d = D(5); show!(e.0, d.0); }; f(); show!("end"); }
