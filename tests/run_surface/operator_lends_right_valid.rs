#[derive(Clone, Copy)] pub struct F(u8);
impl<'a> std::ops::Mul<&'a F> for &'a F { type Output = F; fn mul(self, o: &'a F) -> F { F(self.0 * o.0) } }
pub struct G(u8);
impl<'a, 'b> std::ops::Mul<&'b G> for &'a G { type Output = G; fn mul(self, o: &'b G) -> G { G(self.0 * o.0) } }
fn a(v: &mut [F]) { let mut acc = F(1); for i in v.iter_mut() { let t = &acc * i; i.0 = 1; acc = t; } }
fn b(v: &mut [G]) { let mut acc = G(1); for i in v.iter_mut() { let t = &acc * i; i.0 = 1; acc = t; } }
fn c(i: &mut G) { let acc = G(1); let t = &acc * i; i.0 = t.0; let u = &acc * i; drop(u); }
fn main() {}
