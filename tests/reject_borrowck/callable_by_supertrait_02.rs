// lifetime
use std::future::Future; use std::sync::Arc;
pub type In<'a> = &'a str; pub type Re<'a, T> = std::result::Result<(In<'a>, T), u8>;
pub fn fm<'a, F, T>(mut f: F, m: &'a str) -> impl FnMut(In<'a>) -> Re<'a, T> where F: FnMut(In<'a>) -> Re<'a, T> { move |i| f(i) }
pub fn f2<'a, F, T>(mut f: F, m: &'static str) -> impl FnMut(&'a str) -> Result<(&'a str, T), u8> where F: FnMut(&'a str) -> Result<(&'a str, T), u8> { move |i| f(i) }
pub fn w1(i: In<'_>) -> Re<'_, &str> { Ok((i, i)) }
pub trait Rs {} pub type Bx = Box<dyn Rs>; pub trait Rd: Send + Sync { fn open(&self, r: u8) -> impl Future<Output = Result<(u8, Box<dyn Rs>), u8>>; } pub trait Rn { fn on<'a>(&'a self, r: u8) -> std::pin::Pin<Box<dyn Future<Output = Result<(u8, Box<dyn Rs>), u8>> + 'a>>; }
pub struct Ct { r: Arc<dyn Rn> } pub struct Cg<R> { r: R } pub struct Ci<R> { c: Arc<Cg<R>>, r: Option<Box<dyn Rs>> } pub struct Cr<R> { c: Arc<Cg<R>>, o: Option<Ci<R>> } pub struct Cs { c: Arc<Ct>, o: Option<Box<dyn Rs>> }
pub trait Ps<'a, V>: FnMut(In<'a>) -> Re<'a, V> {} impl<'a, V, F> Ps<'a, V> for F where F: FnMut(In<'a>) -> Re<'a, V> {} pub fn wf<'a, P, V>(mut p: P, m: &'a str) -> impl Ps<'a, V> where P: Ps<'a, V> { move |i: In<'a>| p(i) } pub fn sg(s: &str) -> impl Ps<'_, &str> { wf(w1, s) }
impl<T: Rn + Send + Sync + ?Sized> Rd for Arc<T> { fn open(&self, r: u8) -> impl Future<Output = Result<(u8, Box<dyn Rs>), u8>> { std::future::ready(Err(r)) } } pub type Rr = Arc<dyn Rn + Send + Sync>; pub struct Cc { r: Rr } impl Cc { pub fn rr(&self) -> &Rr { &self.r } }
fn i<'a>(i: In<'a>) -> Re<'static, &'a str> { wf(w1, "x")(i) } //~ ERROR
fn main() {}
