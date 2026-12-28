use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl Add for D { type Output = D; fn add(self, o: D) -> D { D(self.0 + o.0) } } impl Add<u8> for D { type Output = D; fn add(self, o: u8) -> D { D(self.0 + o) } }
fn t(n: u8) -> u8 { if n == 7 { panic!("t") } n }
fn main() { let x = D(1) + D(2) + 3 + D(4); show!(x.0); let y = x + t(6) + t(7); show!(y.0); }
