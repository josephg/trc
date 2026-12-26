// E0597
pub enum Op<T> { No, Yes(T) }
pub trait Ad<R = Self> { type Output; fn ad(self, r: R) -> Self::Output; }
impl Ad for u8 { type Output = u8; fn ad(self, r: u8) -> u8 { self + r } }
impl<'a> Ad<&'a u8> for u8 { type Output = u8; fn ad(self, r: &'a u8) -> u8 { self + *r } }
impl<'a> Ad<u8> for &'a u8 { type Output = u8; fn ad(self, r: u8) -> u8 { *self + r } }
pub struct O<T>(pub T);
pub trait Ip<'py>: Sized { type Error; type Target; fn ip(self, p: &'py u8) -> Result<u8, Self::Error>; }
fn e() {} impl<'a, 'py, T> Ip<'py> for &'a Option<T> where &'a T: Ip<'py> { type Error = <&'a T as Ip<'py>>::Error; type Target = u8; fn ip(self, p: &'py u8) -> Result<u8, Self::Error> { let o: Option<T> = None; o.as_ref().unwrap().ip(p) } } //~ ERROR
fn main() {}
