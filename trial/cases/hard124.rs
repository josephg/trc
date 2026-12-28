use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut x = D(0); let mut i = 1; while i < 4 { x = D(i); if i == 2 { drop(x); show!("|"); i += 1; x = D(9); } i += 1; } show!("end"); let _ = &x; }
