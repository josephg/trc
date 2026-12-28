use lab::*; #[derive(Clone, Copy, PartialEq)] struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
impl Mul<i32> for V { type Output = V; fn mul(self, k: i32) -> V { V(self.0 * k, self.1 * k) } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0, -self.1) } }
fn main() { let v = V(1, 2) + V(3, 4) * 2; let w = -v; show!(w.0, w.1, v == V(7, 10), v != w); }
