trait Dyn: Copy {} struct F<'a, C: Dyn, T: ?Sized>(&'a T, C); struct G<'a, C: Dyn, B: Dyn, T: ?Sized>(&'a T, C, B); impl Dyn for u8 {}
impl<'a, C: Dyn, T: ?Sized> F<'a, C, T> { const fn on<B: Dyn>(self, b: B) -> G<'a, C, B, T> { let Self(i, f) = self; G(i, f, b) } }
fn main() { let g = F("x", 1u8).on(2u8); println!("{} {} {}", g.0, g.1, g.2); }
