// E0502
use std::fmt::*;
pub trait Vis<'de> { type Value; } pub struct Cn<'de>(&'de u8); pub trait Dz<'de>: Sized { type Error; fn a<V: Vis<'de>>(self, v: V) -> std::result::Result<V::Value, Self::Error> where V: Vis<'de, Value = Cn<'de>>; }
pub struct Cd<'de, E>(Cn<'de>, E); pub struct Fl<'a, 'de, E>(&'a mut Vec<Cn<'de>>, E);
pub struct Li<T>(T); pub trait Tk { type Out; type Back<'a> where Self: 'a; fn go(self) -> Self::Out; }
impl<'de, E> Dz<'de> for Cd<'de, E> { type Error = E; fn a<V>(self, v: V) -> std::result::Result<V::Value, Self::Error> where V: Vis<'de, Value = Cn<'de>> { Ok(self.0) } } fn a() {}
fn e<T>(l: &mut Vec<T>) -> usize where for<'a> &'a T: IntoIterator { let i = (&l[0]).into_iter(); l.clear(); i.count() } //~ ERROR
fn main() {}
