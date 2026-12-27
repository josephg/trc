// lifetime
pub trait Bd<'a> { fn g(&self) -> &'a u8; } impl<'a> Bd<'a> for &'a u8 { fn g(&self) -> &'a u8 { *self } } pub trait Of<T> { fn t(&self) -> T; } impl<'a> Of<&'a u8> for u8 { fn t(&self) -> &'a u8 { &1 } }
fn f<'a>(x: &'a u8) -> impl Iterator<Item: Of<&'a u8>> { std::iter::once(1u8) } fn u<'a>(x: &'a u8) -> &'static u8 { f(x).next().unwrap().t() } //~ ERROR
fn main() {}
