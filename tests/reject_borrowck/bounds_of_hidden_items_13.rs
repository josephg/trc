// lifetime
pub trait Bd<'a> { fn g(&self) -> &'a u8; } impl<'a> Bd<'a> for &'a u8 { fn g(&self) -> &'a u8 { *self } } pub trait Of<T> { fn t(&self) -> T; } impl<'a> Of<&'a u8> for u8 { fn t(&self) -> &'a u8 { &1 } }
fn f<'a, 'b, I: Iterator<Item: Bd<'b>>>(x: I) -> impl Iterator<Item: Bd<'a>> + use<'a, 'b, I> { x } //~ ERROR
fn main() {}
