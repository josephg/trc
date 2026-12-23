// Which impl and which bound says what a type is.
#![feature(specialization, dispatch_from_dyn, unsize, coerce_unsized)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    trait D { fn d(&self) -> u8; } struct W([u8]); impl D for W { fn d(&self) -> u8 { self.0.len() as u8 } } impl<T: ?Sized + D> D for &T { fn d(&self) -> u8 { (**self).d() + 10 } }
    impl W { unsafe fn new(b: &[u8]) -> &W { unsafe { &*(b as *const [u8] as *const W) } } }
    struct B; impl B { fn field(&mut self, x: &dyn D) -> &mut B { assert!(x.d() == 13); self } fn fin(&self) {} }
    pub fn main() { B.field(&unsafe { W::new(&[1, 2, 3]) }).fin(); B.field(&{ unsafe { W::new(&[1, 2, 3]) } }); B.field(&if true { unsafe { W::new(&[1, 2, 3]) } } else { loop {} }); }
}
mod b {
    struct P<'a> { x: &'a str } trait T { fn u(&self) -> Option<P<'_>> { None } } impl T for u8 { fn u(&self) -> Option<P<'_>> { Some(P { x: "a" }) } }
    pub fn main() { assert!(1u8.u().unwrap().x == "a"); let s: Option<&dyn Fn(P<'_>) -> u8> = Some(&|p| p.x.len() as u8); assert!(s.unwrap()(P { x: "bc" }) == 2); }
}
mod c {
    use std::marker::PhantomData; use std::ptr::NonNull;
    enum Ty<'a> { P { v: NonNull<()>, #[cfg(not(any(foo, bar)))] f: fn(u8), #[cfg(foo)] g: u8, _l: PhantomData<&'a ()> }, C(u16) } struct A<'a> { ty: Ty<'a> }
    macro_rules! new { ($t:ty, $x:expr) => { A { ty: Ty::P { v: NonNull::<$t>::from($x).cast(), #[cfg(not(any(foo, bar)))] f: { let f: fn(u8) = |_| {}; f }, #[cfg(any(foo, bar))] f: |x| {}, _l: PhantomData } } } }
    fn f<T>(x: &T) -> A<'_> { new!(T, x) }
    pub fn main() { let a = f(&3u8); if let Ty::P { v, f, .. } = a.ty { f(1); assert!(unsafe { *v.cast::<u8>().as_ref() } == 3); } }
}
mod d {
    trait D { fn d(&self) -> u8; } impl D for () { fn d(&self) -> u8 { 1 } } impl D for usize { fn d(&self) -> u8 { 2 } }
    trait P { type M: D + Copy; fn m(&self) -> Self::M; } impl P for u8 { type M = (); fn m(&self) {} } impl P for u16 { type M = usize; fn m(&self) -> usize { 1 } }
    fn g(x: &dyn D) -> u8 { x.d() }
    fn meta<T: ?Sized + P>(x: *const T) -> T::M { unsafe { (*x).m() } }
    fn f<T: ?Sized + P>(x: *const T) -> u8 { g(&meta(x)) + g(&unsafe { (*x).m() }) }
    pub fn main() { assert!(f(&1u8) == 2 && f(&1u16) == 4); }
}
mod e {
     unsafe trait TL: Iterator {}
    trait Ext<T> { fn one(&mut self, t: T); }
    trait SE<I> { fn ext(&mut self, i: I) -> u8; }
    impl<E, I, T> SE<I> for E where E: Ext<T>, I: Iterator<Item = T> { default fn ext(&mut self, i: I) -> u8 { for x in i { self.one(x) } 1 } }
    impl<E, I, T> SE<I> for E where E: Ext<T>, I: TL<Item = T> { fn ext(&mut self, i: I) -> u8 { for x in i { self.one(x) } 2 } }
    struct S(u32); impl Ext<u8> for S { fn one(&mut self, t: u8) { self.0 += t as u32; } }
    struct It(u8); impl Iterator for It { type Item = u8; fn next(&mut self) -> Option<u8> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } } unsafe impl TL for It {}
    struct It2(u8); impl Iterator for It2 { type Item = u8; fn next(&mut self) -> Option<u8> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }
    fn d<A, B, T>(c: &mut A, i: T) -> u8 where A: Ext<B>, T: IntoIterator<Item = B> { SE::ext(c, i.into_iter()) }
    pub fn main() { let mut s = S(0); assert!(s.ext(It(3)) == 2 && s.0 == 3); assert!(d(&mut s, It(3)) == 2 && d(&mut s, It2(4)) == 1 && s.0 == 12); }
}
mod f {
    trait D { fn d(&self) -> u8; } impl D for () { fn d(&self) -> u8 { 1 } } impl D for usize { fn d(&self) -> u8 { 2 } }
    trait P { type M: D + Copy; } impl<T> P for T { type M = (); }
    fn g(x: u8, y: &dyn D, z: &mut u8) -> u8 { *z + x + y.d() }
    const fn meta<T: ?Sized + P>(_x: *const T) -> <T as P>::M { loop {} }
    trait Q { fn f(&self, z: &mut u8) -> u8; }
    impl<T: ?Sized + P> Q for *const T { fn f(&self, z: &mut u8) -> u8 { let p: *const T = *self; if false { return g(1, &meta(p), z); } if false { g(3, &meta(p), z) } else { 2 } } }
    pub fn main() { assert!((&3u8 as *const u8).f(&mut 0) == 2); }
}
mod g {
    use std::ops::{CoerceUnsized, DispatchFromDyn}; use std::marker::Unsize; use std::ptr::NonNull;
    struct P<T: ?Sized>(NonNull<T>);
    impl<T: ?Sized> Clone for P<T> { fn clone(&self) -> Self { *self } } impl<T: ?Sized> Copy for P<T> {}
    impl<T: ?Sized, U: ?Sized> CoerceUnsized<P<U>> for P<T> where T: Unsize<U> {}
    impl<T: ?Sized, U: ?Sized> DispatchFromDyn<P<U>> for P<T> where T: Unsize<U> {}
    struct C<T: ?Sized>(T);
    impl<T: DispatchFromDyn<U>, U> DispatchFromDyn<C<U>> for C<T> {}
    impl<T: CoerceUnsized<U>, U> CoerceUnsized<C<U>> for C<T> {}
    pub fn main() { let a = [1u8, 2, 3]; let p: P<[u8]> = P(NonNull::from(&a)); let q = p; assert!(unsafe { q.0.as_ref() }.len() == 3); }
}
fn main() { a::main(); b::main(); c::main(); d::main(); e::main(); f::main(); g::main(); }
