trait Gs<T> { type Len; type Item; type Seq; fn i(self) -> Self::Item; } trait Ms<T, U>: Gs<T> { type Mapped: Gs<U>; } type M<S, T, U> = <<S as Ms<T, U>>::Mapped as Gs<U>>::Seq;
impl Gs<u8> for u8 { type Len = i8; type Item = u8; type Seq = u8; fn i(self) -> u8 { self } } impl Gs<u16> for u16 { type Len = i8; type Item = u16; type Seq = u16; fn i(self) -> u16 { self } } impl Gs<u32> for u32 { type Len = i8; type Item = u32; type Seq = u32; fn i(self) -> u32 { self } }
impl Ms<u8, u32> for u8 { type Mapped = u32; } impl Ms<u16, u32> for u16 { type Mapped = u32; }
trait Z<T>: Gs<T> + Sized { fn zip<B, R, U, F>(self, r: R, f: F) -> M<Self, T, U> where Self: Ms<T, U>, R: Ms<B, U, Mapped = M<Self, T, U>>, R: Gs<B, Len = Self::Len>, F: FnOnce(Self::Item, R::Item) -> M<Self, T, U> { f(self.i(), r.i()) } }
impl Z<u8> for u8 {}
fn main() { println!("{}", 5u8.zip(6u16, |a, b| a as u32 * b as u32)); }
