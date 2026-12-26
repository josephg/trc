
 pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; }
fn a() {}
fn b<'x, S>(s: &mut S, r: &'x mut u8) -> S::Out where S: Sy<In = &'x mut u8> { s.run(r) }
fn d<'x, S>(s: &mut S, r: &'x mut u8) -> S::Out where S: Sz<In = In<&'x mut u8>> { s.rr(r) }
fn f<S>(s: &mut S, r: &mut u8) -> S::Out where S: Sz<In = InM<'static, u8>> { s.rr(r) }
fn main() {}
