// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
#[derive(Clone, Copy)] struct V(i64); impl core::ops::Mul<V> for i64 { type Output = V; fn mul(self, o: V) -> V { V(self * o.0) } } impl core::ops::Mul<i64> for V { type Output = i64; fn mul(self, o: i64) -> i64 { self.0 * o } } impl core::ops::Neg for V { type Output = i64; fn neg(self) -> i64 { -self.0 } }
fn main() { let c = 3; let v: V = (if c > 2 { 3 } else { 4 }) * V(3); let w: i64 = (if c > 2 { V(3) } else { V(4) }) * 3; let x: i64 = ({ V(4) }) * 3 + 1; let y: i64 = -(if c > 2 { V(3) } else { V(4) }); say(v.0); say(w); say(x); say(y); }
