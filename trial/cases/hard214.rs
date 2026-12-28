use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut a = None; let mut i = 0; while i < 3 { let b = a; if i == 1 { drop(b); show!("dropped") } a = Some(D(i)); i += 1; } show!("end"); }
