use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn eat(d: D) { show!("eat", d.0); }
fn main() { let a = D(1); let b = D(2); eat(a); let e: Option<u8> = None; e.unwrap(); eat(b); }
