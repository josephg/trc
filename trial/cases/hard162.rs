use lab::*; struct W(u8); impl AddAssign<u8> for W { fn add_assign(&mut self, n: u8) { self.0 += n } }
fn main() { let mut w = W(1); w += w.0; w += 3; show!(w.0); }
