pub struct Op<'a>(&'a u8); pub trait Vo<'a> { type Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output; fn sv(&mut self) -> Option<&mut dyn Vs<'a, Output = Self::Output>> { None } fn a(&mut self, x: u8) -> Self::Output; }
pub trait Vs<'a>: Vo<'a> { fn b(&mut self) -> Self::Output; }
pub trait Pr<I> { type Output; fn parse(&mut self, i: I) -> (I, Self::Output); } pub fn mk<'a>() -> impl Pr<&'a u8, Output = &'a u8> { M } pub fn m2<I: Clone>(i: I) -> impl Pr<I, Output = I> { M } pub struct M; impl<I: Clone> Pr<I> for M { type Output = I; fn parse(&mut self, i: I) -> (I, I) { (i.clone(), i) } }
pub fn use_it<I, P: Pr<I>>(mut p: P, i: I) -> P::Output { p.parse(i).1 }
fn a() {} impl<'a, 'b, V: Vo<'a> + ?Sized> Vo<'a> for &'b mut V { type Output = V::Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output { V::vo(*self, o) } fn sv(&mut self) -> Option<&mut dyn Vs<'a, Output = V::Output>> { V::sv(*self) } fn a(&mut self, x: u8) -> Self::Output { V::a(&mut *self, x) } }
fn b() {} impl<'a, V: Vo<'a> + ?Sized> Vo<'a> for Box<V> { type Output = V::Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output { V::vo(&mut *self, o) } fn sv(&mut self) -> Option<&mut dyn Vs<'a, Output = V::Output>> { V::sv(&mut *self) } fn a(&mut self, x: u8) -> Self::Output { V::a(&mut *self, x) } }
fn c<'x>(i: &'x u8) -> &'x u8 { mk().parse(i).1 }
fn f<'x>(i: &'x u8, j: &'static u8) -> &'x u8 { m2(j).parse(i).1 }
fn h<'x>(i: &'x u8, j: &'static u8) -> &'x u8 { use_it(m2(i), j) }
fn k<'x>(i: &'x u8, p: &mut dyn Pr<&'x u8, Output = &'x u8>) -> &'x u8 { p.parse(i).1 }
fn m() {} pub fn tw<'a, 'b>(x: &'b u8) -> impl Pr<&'a u8, Output = &'a u8> + use<'a, 'b> { M }
fn main() {}
