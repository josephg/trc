// E0515
use std::ffi::OsString; use std::borrow::Cow;
pub struct R0 { items: Vec<OsString> } impl R0 { pub fn insert(&mut self, c: &usize, insert_items: impl IntoIterator<Item = impl Into<OsString>>,) { self.items.splice(*c..*c, insert_items.into_iter().map(Into::into),); } }
pub trait Nx<'z> { type It; fn nx(&self) -> Self::It; } pub struct Zz; impl<'z> Nx<'z> for Zz { type It = Option<&'z str>; fn nx(&self) -> Option<&'z str> { None } }
pub fn put<'z, N: Nx<'z>>(n: &N, z: &'z str) -> N::It { let _ = z; n.nx() }
pub struct W<'a>(std::iter::Map<std::slice::Iter<'a, u8>, fn(&'a u8) -> &'a u8>); impl<'a> W<'a> { fn n(&mut self) -> Option<&'a u8> { self.0.next() } fn w(v: &'a [u8]) -> Self { W(v.iter().map(|x| x)) } }
fn c() -> Vec<Cow<'static, str>> { let s = String::new(); let r: Vec<_> = [&*s].into_iter().map(Cow::Borrowed).collect(); r } //~ E0515
fn main() {}
