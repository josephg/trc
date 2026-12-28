use lab::*; struct W(u8);
impl AddAssign<u8> for W { fn add_assign(&mut self, r: u8) { show!("add"); self.0 += r; } }
fn p(s: &str) -> usize { show!(s); 0 }
fn main() { let mut a = [W(1), W(2)]; a[p("left")] += { p("right"); 4 }; show!(a[0].0); }
