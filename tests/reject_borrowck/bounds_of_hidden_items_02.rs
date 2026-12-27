// lifetime
pub trait Bd<'a> { fn g(&self) -> &'a u8; } impl<'a> Bd<'a> for &'a u8 { fn g(&self) -> &'a u8 { *self } } pub trait Of<T> { fn t(&self) -> T; } impl<'a> Of<&'a u8> for u8 { fn t(&self) -> &'a u8 { &1 } }
fn f<'a>(x: impl Iterator<Item: Bd<'a>>) -> &'static u8 { let mut x = x; x.next().unwrap().g() } //~ ERROR
fn main() {}
