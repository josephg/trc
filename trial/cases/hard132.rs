use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let r = 'a: loop { let _x = D(1); loop { let _y = D(2); break 'a 5 } }; show!(r); let v = 'b: { let _z = D(3); if r == 5 { break 'b 1 } 2 }; show!(v); }
