pub trait Dc { fn g(&self) -> u8; } impl Dc for u8 { fn g(&self) -> u8 { *self } }
pub struct F<'a, C: Dc, T: ?Sized>(&'a T, C); pub struct G<'a, X: Dc, Y: Dc, T: ?Sized>(&'a T, X, Y);
impl<'a, C: Dc + Copy, T: ?Sized> F<'a, C, T> { pub const fn on<Y: Dc>(self, y: Y) -> G<'a, C, Y, T> { let Self(i, f) = self; G(i, f, y) } }
pub struct S; impl Drop for S { fn drop(&mut self) {} }
fn main() { const G1: G<u8, u8, str> = F("x", 1u8).on(2); println!("{} {}", G1.0, G1.1 + G1.2); let _s = S; }
