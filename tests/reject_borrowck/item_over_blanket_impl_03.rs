// E0621
pub trait Ii { type Item; type Iter: Iterator<Item = Self::Item>; fn ii(self) -> Self::Iter; }
pub trait Pi { type Of; } impl<T: Pi + Iterator> Ii for T { type Item = T::Item; type Iter = T; fn ii(self) -> T { self } }
impl<'d, T: Send> Ii for &'d mut [T] { type Item = &'d mut T; type Iter = std::slice::IterMut<'d, T>; fn ii(self) -> Self::Iter { self.iter_mut() } }
pub trait Rm<'d> { type Iter: Iterator<Item = Self::Item>; type Item: Send + 'd; fn rm(&'d mut self) -> Self::Iter; }
impl<'d, I: 'd + ?Sized> Rm<'d> for I where &'d mut I: Ii, <&'d mut I as Ii>::Item: Send { type Iter = <&'d mut I as Ii>::Iter; type Item = <&'d mut I as Ii>::Item; fn rm(&'d mut self) -> Self::Iter { self.ii() } }
pub trait Ps<T: Send> { fn asm(&mut self) -> &mut [T]; }
impl<T: Send> Ps<T> for [T] { fn asm(&mut self) -> &mut [T] { self } }
fn f<'a, T: Send>(l: &mut [T], m: &'a mut [T]) -> std::slice::IterMut<'a, T> { m.rm(); l.rm() } //~ ERROR
fn main() {}
