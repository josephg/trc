pub struct Op<'a>(&'a u8); pub trait Vo<'a> { type Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output; fn a(&mut self, x: u8) -> Self::Output; } pub trait Vs<'a>: Vo<'a> { fn b(&mut self) -> Self::Output; fn c(&mut self, x: u8) -> Self::Output; }
impl<'a, 'b, V: Vo<'a> + ?Sized> Vo<'a> for &'b mut V { type Output = V::Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output { V::vo(*self, o) } fn a(&mut self, x: u8) -> Self::Output { V::a(&mut *self, x) } }
fn a() {} impl<'a, 'b, V: Vs<'a> + ?Sized> Vs<'a> for &'b mut V { fn b(&mut self) -> Self::Output { V::b(&mut *self) } fn c(&mut self, x: u8) -> Self::Output { V::c(&mut *self, x) } }
fn main() {}
