pub trait Up<'a> { fn g(&self) -> &'a str; } impl<T> Up<'static> for Vec<T> { fn g(&self) -> &'static str { "" } } impl<'a> Up<'a> for Option<&'a str> { fn g(&self) -> &'a str { "" } }
pub struct W<T>(T); pub trait Ky { type K; }
pub fn u<'a, T>(t: &'a Vec<T>) -> &'a str where W<T>: Up<'a> { "" }
fn a<'a, T>(t: &'a W<T>) -> &'a str where W<T>: Up<'a> { t.g() }
fn d<'a, 'b, T>(x: &'a u8, t: &'a W<T>) -> W<T> where W<T>: From<&'a u8> { W::from(x) }
fn f<'a, T: Ky>(x: &'a u8) -> T::K where T::K: From<&'a u8> { x.into() }
fn h<'a, T>(x: &'a [T]) -> Vec<T> where [T]: ToOwned<Owned = Vec<T>>, Vec<T>: 'a { x.to_owned() }
fn i<'a, T>(x: &'a [T]) -> (T, u8) where (T, u8): From<&'a [T]> { x.into() }
fn main() {}
