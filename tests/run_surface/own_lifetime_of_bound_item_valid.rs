
 pub trait Si { type Inn<'i>; } pub struct InM<'a, T>(&'a mut T); impl<T: 'static> Si for InM<'_, T> { type Inn<'i> = &'i mut T; } pub struct Inf<T>(T); impl<T> Si for Inf<T> { type Inn<'i> = T; } fn want<T: 'static, I>(_i: I, v: T) -> T where for<'i> I: Si<Inn<'i> = &'i mut T> { v }
fn a() {}
fn b(x: InM<'_, usize>) -> usize { want(x, 1usize) }
fn main() {}
