// lifetime
pub struct Op<'a>(&'a u8); pub trait Vo<'a> { type Output; fn vo(&mut self, o: &Op<'a>) -> Self::Output; fn sv(&mut self) -> Option<&mut dyn Vs<'a, Output = Self::Output>> { None } fn a(&mut self, x: u8) -> Self::Output; }
pub trait Vs<'a>: Vo<'a> { fn b(&mut self) -> Self::Output; }
pub trait Pr<I> { type Output; fn parse(&mut self, i: I) -> (I, Self::Output); } pub fn mk<'a>() -> impl Pr<&'a u8, Output = &'a u8> { M } pub fn m2<I: Clone>(i: I) -> impl Pr<I, Output = I> { M } pub struct M; impl<I: Clone> Pr<I> for M { type Output = I; fn parse(&mut self, i: I) -> (I, I) { (i.clone(), i) } }
pub fn use_it<I, P: Pr<I>>(mut p: P, i: I) -> P::Output { p.parse(i).1 }
fn i<'x>(i: &'x u8, p: &mut dyn Pr<&'x u8, Output = &'x u8>) -> &'static u8 { p.parse(i).1 } //~ ERROR
fn main() {}
