// lifetime
use std::borrow::Cow; use std::ops::*; use std::path::Path; use std::fmt::Debug; use std::iter::Peekable;
trait Aw<'b, 'c> { fn u(&self) -> &'b u8; } struct Fl<'b, 'c>(&'b u8, &'c u8);
impl<'b, 'c> Aw<'b, 'c> for Fl<'b, 'c> { fn u(&self) -> &'b u8 { self.0 } }
struct Pa<'b, 'c>(Vec<Fl<'b, 'c>>, Vec<Fl<'b, 'c>>); impl<'b, 'c> Pa<'b, 'c> { pub fn fl(&self) -> std::slice::Iter<'_, Fl<'b, 'c>> { self.0.iter() } }
pub fn aw<'a: 'b, 'b, T: Aw<'a, 'b>>(x: &'b T) -> &'b dyn Aw<'a, 'b> { x }
pub fn wa<'b: 'd, 'c: 'd, 'd, I: 'd>(i: I) where I: Iterator<Item = &'d dyn Aw<'b, 'c>> {}
struct Ev<'e>(&'e u8);
struct Dl<I>(I); impl<I: Iterator<Item = Result<T, u8>>, T> Iterator for Dl<I> { type Item = Result<T, u8>; fn next(&mut self) -> Option<Self::Item> { self.0.next() } }
struct De<'e, I> where I: IntoIterator<Item = Result<Ev<'e>, u8>> { ev: Peekable<Dl<<I as IntoIterator>::IntoIter>>, }
struct So<T>(T);
trait Ca<Id: ?Sized> { type St: AsRef<str>; fn fe(&mut self, id: &Id) -> Result<&So<Self::St>, impl Debug>; }
struct Sp<'a>(Cow<'a, str>); impl<'a> Sp<'a> { pub fn raw<T: Into<Cow<'a, str>>>(t: T) -> Sp<'a> { Sp(t.into()) } }
enum Bt<'a> { S(&'a str) } impl<'a> Bt<'a> { pub fn new<S: Into<Cow<'a, str>>>(s: S) -> Cow<'a, str> { s.into() } }
trait Fe: Copy + for<'a> Mul<&'a Self, Output = Self> + Add<Self, Output = Self> + for<'a> Add<&'a Self, Output = Self> {}
trait Cu { type F: Fe; const A: Self::F; }
struct Ip<'a>(Box<dyn Debug + 'a>); impl<'a> Ip<'a> { pub fn ff(p: impl AsRef<Path>) -> Self { Ip(Box::new(1)) } }
struct Pp<'a>(Vec<Ip<'a>>); impl<'a> Pp<'a> { pub fn ins(&mut self, i: impl IntoIterator<Item = Ip<'a>>) -> &mut Self { self.0.extend(i); self } }
fn b2<'e, I: IntoIterator<Item = Result<Ev<'e>, u8>>>(d: &mut De<'e, I>) -> Option<Ev<'static>> { d.ev.next()?.ok() } //~ ERROR
fn main() {}
