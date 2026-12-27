// lifetime
pub trait Bd<'a> { fn g(&self) -> &'a u8; } impl<'a> Bd<'a> for &'a u8 { fn g(&self) -> &'a u8 { *self } } pub trait Of<T> { fn t(&self) -> T; } impl<'a> Of<&'a u8> for u8 { fn t(&self) -> &'a u8 { &1 } }
fn f<'a>(x: &'a u8) -> Box<dyn Iterator<Item = &'a u8> + 'a> { Box::new(std::iter::once(x)) } fn u<'a>(x: &'a u8) -> &'static u8 { f(x).next().unwrap() } //~ ERROR
fn main() {}
