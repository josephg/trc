pub enum Op<T> { No, Yes(T) }
pub trait Ad<R = Self> { type Output; fn ad(self, r: R) -> Self::Output; }
impl Ad for u8 { type Output = u8; fn ad(self, r: u8) -> u8 { self + r } }
impl<'a> Ad<&'a u8> for u8 { type Output = u8; fn ad(self, r: &'a u8) -> u8 { self + *r } }
impl<'a> Ad<u8> for &'a u8 { type Output = u8; fn ad(self, r: u8) -> u8 { *self + r } }
pub struct O<T>(pub T);
pub trait Ip<'py>: Sized { type Error; type Target; fn ip(self, p: &'py u8) -> Result<u8, Self::Error>; }
fn a() {} impl<'a, T> Ad<&'a Self> for O<T> where T: Ad<&'a T> { type Output = O<<T as Ad<&'a T>>::Output>; fn ad(self, r: &'a Self) -> Self::Output { O((self.0).ad(&r.0)) } }
fn b() {} impl<'a, T> Ad<T> for &'a O<T> where &'a T: Ad<T> { type Output = O<<&'a T as Ad<T>>::Output>; fn ad(self, r: T) -> Self::Output { O((self.0).ad(r)) } }
fn c() {} impl<'a, 'py, T> Ip<'py> for &'a Option<T> where &'a T: Ip<'py> { type Error = <&'a T as Ip<'py>>::Error; type Target = u8; fn ip(self, p: &'py u8) -> Result<u8, Self::Error> { self.as_ref().map_or_else(|| Ok(*p), |v| v.ip(p)) } }
fn d() {} impl<'a, 'py, T> Ip<'py> for &'a Op<T> where &'a T: Ip<'py> { type Error = <&'a T as Ip<'py>>::Error; type Target = u8; fn ip(self, p: &'py u8) -> Result<u8, Self::Error> { match self { Op::Yes(v) => v.ip(p), Op::No => Ok(1) } } }
fn f() {} impl<'a, T> Ad for &'a O<T> where &'a T: Ad { type Output = O<<&'a T as Ad>::Output>; fn ad(self, r: Self) -> Self::Output { O((self.0).ad(&r.0)) } }
fn main() {}
