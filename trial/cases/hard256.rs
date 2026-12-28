use lab::*; struct N(u8); 
impl Add for N { type Output = N; fn add(self, r: N) -> N { show!("add", self.0, r.0); N(self.0 + r.0) } }
impl Mul<u8> for &N { type Output = u8; fn mul(self, r: u8) -> u8 { self.0 * r } }
impl Neg for N { type Output = i32; fn neg(self) -> i32 { -(self.0 as i32) } }
impl PartialEq for N { fn eq(&self, o: &N) -> bool { show!("eq"); self.0 == o.0 } fn ne(&self, o: &N) -> bool { show!("ne"); self.0 != o.0 } }
fn mk(n: u8) -> N { show!(n); N(n) }
fn main() { let x = mk(1) + mk(2) + { show!("last"); mk(3) }; show!(&x * 2, x == mk(6), x != mk(6)); show!(-x); }
