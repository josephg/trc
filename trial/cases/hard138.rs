use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { if D(1).0 == 1 { show!("then"); } while D(2).0 == 3 {} match D(4).0 { 4 => show!("arm"), _ => {} } show!("end"); }
