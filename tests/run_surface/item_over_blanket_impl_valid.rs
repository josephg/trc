pub trait Ii { type Item; type Iter: Iterator<Item = Self::Item>; fn ii(self) -> Self::Iter; }
pub trait Pi { type Of; } impl<T: Pi + Iterator> Ii for T { type Item = T::Item; type Iter = T; fn ii(self) -> T { self } }
impl<'d, T: Send> Ii for &'d mut [T] { type Item = &'d mut T; type Iter = std::slice::IterMut<'d, T>; fn ii(self) -> Self::Iter { self.iter_mut() } }
pub trait Rm<'d> { type Iter: Iterator<Item = Self::Item>; type Item: Send + 'd; fn rm(&'d mut self) -> Self::Iter; }
impl<'d, I: 'd + ?Sized> Rm<'d> for I where &'d mut I: Ii, <&'d mut I as Ii>::Item: Send { type Iter = <&'d mut I as Ii>::Iter; type Item = <&'d mut I as Ii>::Item; fn rm(&'d mut self) -> Self::Iter { self.ii() } }
pub trait Ps<T: Send> { fn asm(&mut self) -> &mut [T]; }
impl<T: Send> Ps<T> for [T] { fn asm(&mut self) -> &mut [T] { self } }
fn a<T: Send + Clone>(s: &mut [T]) -> Vec<T> { let l = s.asm(); l.rm().map(|x| x.clone()).collect() }
fn b<T: Send>(s: &mut [T]) -> Vec<(usize, u8)> { let l = s.asm(); let v = l.rm().enumerate().map(|(i, _)| (i, 1u8)).collect(); l.swap(0, 1); v }
fn c<T: Send>(l: &mut [T]) -> std::slice::IterMut<'_, T> { l.rm() }
fn g() {} pub trait Pz<T: Send>: Ps<T> { fn z<K: Send, F: Fn(&T) -> K>(&mut self, f: F) -> Vec<K> { let l = self.asm(); let v: Vec<_> = l.rm().enumerate().map(|(_, x)| f(&*x)).collect(); l.swap(0, 1); v } }
fn h() {} pub trait Py<T: Send>: Ps<T> { fn z<K: Send, F: Fn(&T) -> K>(&mut self, f: F) -> Vec<K> { let l = self.asm(); macro_rules! q { ($t:ty) => {{ let v: Vec<_> = l.rm().enumerate().map(|(i, x)| (f(&*x), i as $t)).collect(); l.swap(0, 1); return v.into_iter().map(|x| x.0).collect(); }} } if l.len() < 9 { q!(u8) } q!(u16) } }
fn main() {}
