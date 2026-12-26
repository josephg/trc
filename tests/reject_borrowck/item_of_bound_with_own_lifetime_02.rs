// lifetime
pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Wi<S, T>(S, T);
fn g<'x, 'y, S>(s: &mut S, r: &'y mut u8) -> S::Out where S: Sz<In = In<&'x mut u8>> { s.rr(r) } //~ ERROR
fn main() {}
