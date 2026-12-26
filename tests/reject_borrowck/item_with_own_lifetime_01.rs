// lifetime
pub struct Tl { env: Vec<(String, String)> } impl Tl { pub fn env(&self) -> impl IntoIterator<Item = &(String, String)> { &self.env } }
pub trait Sy<'d> { fn name(&self) -> &'d [u8]; }
pub trait Ob<'d> { type Sy<'f>: Sy<'d> where Self: 'f, 'd: 'f; type It<'f>: Iterator<Item = Self::Sy<'f>> where Self: 'f, 'd: 'f; type Tb<'f>: Tb<'d, Sy = Self::Sy<'f>, It = Self::It<'f>> where Self: 'f, 'd: 'f; fn it<'f>(&'f self) -> Self::It<'f>; fn tb<'f>(&'f self) -> Self::Tb<'f>;
  fn by<'f>(&'f self, n: &[u8]) -> Option<Self::Sy<'f>> { self.it().find(|s| s.name() == n) } }
pub trait Tb<'d> { type Sy: Sy<'d>; type It: Iterator<Item = Self::Sy>; fn all(&self) -> Self::It; }
pub trait Up<'a> { type Rf: 'a; } pub trait Sl<'a>: Up<'a> { fn raw(p: *const u8, _: usize) -> Self::Rf; } pub struct Ad<T>(T); impl<'a> Up<'a> for Ad<[u8; 1]> { type Rf = &'a [u8]; } impl<'a> Sl<'a> for Ad<[u8; 1]> { fn raw(p: *const u8, n: usize) -> Self::Rf { unsafe { std::slice::from_raw_parts(p, n) } } }
pub trait IP { type It; fn ip(self) -> Self::It; } impl<'a, T> IP for &'a mut Vec<T> { type It = std::slice::IterMut<'a, T>; fn ip(self) -> Self::It { self.iter_mut() } }
pub trait IM<'d> { type It; fn im(&'d mut self) -> Self::It; } impl<'d, I: 'd + ?Sized> IM<'d> for I where &'d mut I: IP { type It = <&'d mut I as IP>::It; fn im(&'d mut self) -> Self::It { self.ip() } }
fn b<'a, 'b>(t: &'a Tl) -> Vec<&'b str> { t.env().into_iter().map(|(a, _)| &a[..]).collect() } //~ ERROR
fn main() {}
