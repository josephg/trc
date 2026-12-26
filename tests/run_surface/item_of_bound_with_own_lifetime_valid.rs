mod part1 {
pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Wi<S, T>(S, T);
fn g<'x, S>(s: &mut S, r: &'x mut u8) -> S::Out where S: Sz<In = In<&'x mut u8>> { s.rr(r) }
impl<S, T> Wi<S, T> where S: Sz<In = InM<'static, T>>, T: 'static { fn go(&mut self) -> S::Out { self.0.rr(&mut self.1) } }
struct Ws<S, T>(S, T); fn wi<T, I, M, F: Fs<I, M>>(f: F, v: T) -> Ws<F, T> where for<'i> I: Si<Inn<'i> = &'i mut T>, T: 'static { Ws(f, v) } trait Fs<I, M> {} impl<T: 'static, F: FnMut(InM<'_, T>)> Fs<InM<'static, T>, u8> for F {} fn sy(v: InM<'_, usize>) {} fn a() { let mut s = wi(sy, 42usize); let _y = &mut s.1; }
}
mod part2 {
pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Wi<S, T>(S, T);
fn g<'x, S>(s: &mut S, r: &'x mut u8) -> S::Out where S: Sz<In = InM<'static, u8>> { s.rr(r) }
impl<S, T> Wi<S, T> where for<'i> S: Sz<In: Si<Inn<'i> = &'i mut T>>, T: 'static { fn go(&mut self) -> S::Out { self.0.rr(&mut self.1) } }
}
mod part3 {
pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Wi<S, T>(S, T);
impl<S, T> Wi<S, T> where for<'i> S: Sz<In: Si<Inn<'i> = &'i mut T>>, T: 'static { fn go<'a>(&'a mut self, t: &'a mut T) -> &'a mut T { self.0.rr(t); t } }
}
mod part4 {
pub trait Si { type Inn<'i>; } pub trait Sy { type In; type Out; fn run(&mut self, i: Self::In) -> Self::Out; } pub trait Sz { type In: Si; type Out; fn rr(&mut self, i: <Self::In as Si>::Inn<'_>) -> Self::Out; } pub struct In<T>(T); impl<T> Si for In<T> { type Inn<'i> = T; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Wi<S, T>(S, T);
impl<S, T> Wi<S, T> where S: Sz, for<'i> S::In: Si<Inn<'i> = &'i mut T>, T: 'static { fn go(&mut self) -> S::Out { self.0.rr(&mut self.1) } }
}
fn main() {}
