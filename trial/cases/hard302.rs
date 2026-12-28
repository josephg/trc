use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(n: u8) -> D { let r = 'b: { let a = D(1); if n == 1 { break 'b a } let _c = D(2); if n == 2 { break 'b D(3) } D(4) }; show!("got", r.0); r }
fn main() { f(1); f(2); show!(f(3).0); }
