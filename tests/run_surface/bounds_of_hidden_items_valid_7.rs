pub trait Bd<'a> { fn g(&self) -> &'a u8; } impl<'a> Bd<'a> for &'a u8 { fn g(&self) -> &'a u8 { *self } } pub trait Of<T> { fn t(&self) -> T; } impl<'a> Of<&'a u8> for u8 { fn t(&self) -> &'a u8 { &1 } }
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> impl Bd<'a> + use<'a, 'b> { x } fn u<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { f(x, y).g() }
fn main() {}
