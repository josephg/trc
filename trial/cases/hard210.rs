use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut n = 1; for i in 0..3 { let d = D(i); n = n + { let f = move || d.0; f() } * { n += 1; n }; } show!(n); }
