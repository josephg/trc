// lifetime
macro_rules! pj { ($($m:ident)?; $t:ty) => { std::pin::Pin<&'pp $($m)? ($t)> } } pub struct Pr<'pp, T> { a: pj!(mut; T), b: std::pin::Pin<&'pp T>, c: self::pn!(; Vec<T>) } macro_rules! pn { (; $t:ty) => { std::pin::Pin<&'pp $t> } } pub(crate) use pn;
pub struct Py<'py>(pub &'py u8); #[derive(Clone, Copy)] pub struct Bo<'py, T>(pub &'py T); pub trait Ip<'py>: Sized { type Tg; type Ou: Bb<'py, Self::Tg>; type Er: Into<u8>; fn ip(self, p: Py<'py>) -> Result<Self::Ou, Self::Er>; } pub trait Bb<'py, T> { } impl<'py, T> Bb<'py, T> for Bo<'py, T> {}
pub trait Ix<'py>: Ip<'py> + ii::Se { fn or(self, p: Py<'py>) -> Result<Self::Ou, u8> { match self.ip(p) { Ok(o) => Ok(o), Err(e) => Err(e.into()) } } } mod ii { pub trait Se {} impl<'py, T: super::Ip<'py>> Se for T {} } impl<'py, T> Ix<'py> for T where T: Ip<'py> {}
impl<'py> Ip<'py> for () { type Tg = String; type Ou = Bo<'py, Self::Tg>; type Er = u8; fn ip(self, _: Py<'py>) -> Result<Self::Ou, u8> { loop {} } } impl<'py> Ip<'py> for u8 { type Tg = u8; type Ou = Bo<'py, u8>; type Er = u8; fn ip(self, _: Py<'py>) -> Result<Self::Ou, u8> { loop {} } }
pub trait Ca<'py>: Sized { fn ca(self, f: Bo<'_, u8>, p: Py<'py>) -> Bo<'py, u8>; } impl<'py> Ca<'py> for Bo<'py, String> { fn ca(self, f: Bo<'_, u8>, p: Py<'py>) -> Bo<'py, u8> { Bo(p.0) } } impl<'py> Ca<'py> for () { fn ca(self, f: Bo<'_, u8>, p: Py<'py>) -> Bo<'py, u8> { let a = match self.or(Py(p.0)) { Ok(a) => a, Err(_) => loop {} }; a.ca(f, p) } }
fn c<'a, 'b>(x: &'a u8, y: Pr<'b, u8>) -> std::pin::Pin<&'a u8> { y.b } //~ ERROR
fn main() {}
