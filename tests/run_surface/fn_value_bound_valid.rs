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
fn a(p: &Pa) { wa(p.fl().map(aw)); }
fn a2<'b, 'c>(p: &Pa<'b, 'c>) { wa::<_>(p.fl().map(aw).chain(p.fl().map(aw))); }
fn b<'e, I: IntoIterator<Item = Result<Ev<'e>, u8>>>(d: &mut De<'e, I>) -> Option<Ev<'e>> { d.ev.next()?.ok() }
fn c<C: Ca<Id>, Id: ?Sized>(c: &mut C, i: &Id) -> bool { c.fe(i).is_ok() }
fn d<'a>(c: &'a str) -> Vec<Sp<'a>> { c.lines().map(Sp::raw).collect() }
fn d3<'a>(c: impl Into<Cow<'a, str>>) -> Vec<Sp<'a>> { match c.into() { Cow::Borrowed(s) => s.lines().map(Sp::raw).collect(), Cow::Owned(s) => s.lines().map(|v| Sp::raw(v.to_string())).collect() } }
fn e(t: &Cow<str>, n: usize) { let s = match t { Cow::Borrowed(s) => s, Cow::Owned(i) => &i[n..] }; let _ = Bt::new(s); }
fn e2(t: &Bt, b: String, n: usize) -> usize { let s = match t { Bt::S(ref s) => s, _ => &b[n..] }; Bt::new(s).len() }
fn f<C: Cu>(x: C::F) -> C::F { let y = x * &x * &x + &(C::A * &x) + &C::A; y }
fn g<C: Cu>(x: &C::F, y: C::F) -> C::F { x.clone() * x + (y + (y * x)) }
fn h<'a, I: IntoIterator<Item = P>, P: AsRef<Path>>(p: &mut Pp<'a>, i: I) { p.ins(i.into_iter().map(Ip::ff)); }
fn i(r: &[&str], h: bool, f: fn(&[&str])) { let v: Vec<&str> = vec![]; let p; let r = if h { p = pr(r); &p } else { r }; f(r) } pub fn pr<'a>(r: &[&'a str]) -> Vec<&'a str> { r.to_vec() }
fn main() {}
