// `?` and `try` for any type with `Try`.
#![feature(control_flow_into_value, try_trait_v2, try_blocks, try_blocks_heterogeneous, try_trait_v2_residual)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    use std::ops::{Try, ControlFlow, FromResidual};
    fn f(x: ControlFlow<u8, u16>) -> ControlFlow<u8, u16> { let y = x?; ControlFlow::Continue(y + 1) }
    fn g<R: Try<Output = u32>>(x: u32, h: impl Fn(u32) -> R) -> R { let a = h(x)?; R::from_output(a + 1) }
    pub fn main() { assert!(f(ControlFlow::Break(3)) == ControlFlow::Break(3)); assert!(f(ControlFlow::Continue(3)) == ControlFlow::Continue(4)); assert!(g(1, |x| Some(x * 2)) == Some(3)); assert!(g(1, |x| if x == 1 { Err(7u8) } else { Ok(1) }) == Err(7)); }
}
mod b {
    use std::ops::{Try, ControlFlow, FromResidual, Residual};
    use std::convert::Infallible;
    struct Log(std::cell::UnsafeCell<([u8; 100], usize)>); unsafe impl Sync for Log {} static LOG: Log = Log(std::cell::UnsafeCell::new(([0; 100], 0)));
    impl Log { fn with(&self, s: &str) { let l = unsafe { &mut *self.0.get() }; let mut i = 0; while i < s.len() { l.0[l.1] = s.as_bytes()[i]; l.1 += 1; i += 1; } } }
    struct D(&'static str); impl Drop for D { fn drop(&mut self) { LOG.with(self.0); } }
    #[derive(Debug, PartialEq)] enum My<T> { Good(T), Bad(u8) }
    impl<T> Try for My<T> { type Output = T; type Residual = My<Infallible>; fn from_output(t: T) -> Self { My::Good(t) } fn branch(self) -> ControlFlow<My<Infallible>, T> { match self { My::Good(t) => ControlFlow::Continue(t), My::Bad(x) => ControlFlow::Break(My::Bad(x)) } } }
    impl<T> FromResidual<My<Infallible>> for My<T> { fn from_residual(r: My<Infallible>) -> Self { match r { My::Bad(x) => My::Bad(x + 1), My::Good(x) => match x {} } } }
    impl<T> FromResidual<Option<Infallible>> for My<T> { fn from_residual(_: Option<Infallible>) -> Self { My::Bad(0) } }
    impl<T> Residual<T> for My<Infallible> { type TryType = My<T>; }
    fn a(x: My<u8>) -> My<u16> { let y = x?; My::Good(y as u16 * 2) }
    fn b(x: Option<u8>) -> My<u8> { let _d = D("b"); My::Good(x? + 1) }
    fn c(x: ControlFlow<D, D>) -> ControlFlow<D, u8> { let y = x?; LOG.with("g"); LOG.with(y.0); ControlFlow::Continue(1) }
    fn d<R: Try<Output = u32>>(f: &mut dyn FnMut() -> R) -> R { let mut n = 0; while n < 10 { n += f()?; } try { n } }
    fn e(x: u8) -> ControlFlow<u8> { if x > 3 { ControlFlow::Break(x)?; } ControlFlow::Continue(()) }
    fn fold<A, R: Try<Output = A>>(l: &[u8], mut a: A, mut f: impl FnMut(A, u8) -> R) -> R { for x in l { a = f(a, *x)?; } R::from_output(a) }
    pub fn main() {
        assert!(a(My::Good(3)) == My::Good(6) && a(My::Bad(3)) == My::Bad(4));
        assert!(b(Some(3)) == My::Good(4) && b(None) == My::Bad(0));
        assert!(c(ControlFlow::Continue(D("x"))).is_continue()); assert!(c(ControlFlow::Break(D("y"))).is_break());
        let mut i = 0; assert!(d(&mut || { i += 3; Some(i) }) == Some(18)); assert!(d(&mut || { i += 3; if i > 10 { Err("no") } else { Ok(i) } }) == Err("no"));
        assert!(!e(3).is_break() && e(4).break_value() == Some(4));
        assert!(fold(&[1, 2, 200, 100], 0u8, |a, x| a.checked_add(x)).is_none()); assert!(fold(&[1, 2, 3], 0u8, |a, x| if x == 3 { ControlFlow::Break(a) } else { ControlFlow::Continue(a + x) }) == ControlFlow::Break(3u8));
        let t: ControlFlow<u8, u8> = try { ControlFlow::Break(7)?; 3 }; assert!(t == ControlFlow::Break(7));
        let t = try { a(My::Bad(3))?; 3 }; assert!(t == My::Bad(5));
        assert!(matches!(ControlFlow::<u8, u8>::Break(3).map_break(|x| x + 1).into_value(), 4));
        let l = unsafe { &*LOG.0.get() }; assert!(&l.0[..l.1] == b"bbgxxy");
    }
}
mod c {
     use std::ops::*;
    type Ch<T: Try<Residual: Residual<V>>, V> = <T::Residual as Residual<V>>::TryType;
    trait It { type Item; fn next(&mut self) -> Option<Self::Item>; fn collect<B: Fr<Self::Item>>(self) -> B where Self: Sized { B::fr(self) }
      fn tc<B>(&mut self) -> Ch<Self::Item, B> where Self: Sized, Self::Item: Try<Residual: Residual<B>>, B: Fr<<Self::Item as Try>::Output> { tp(By(self), |i| i.collect()) } }
    struct By<'a, T>(&'a mut T); impl<'a, T: It> It for By<'a, T> { type Item = T::Item; fn next(&mut self) -> Option<T::Item> { self.0.next() } }
    trait Fr<T> { fn fr<I: It<Item = T>>(i: I) -> Self; }
    struct G<'a, I, R> { i: I, r: &'a mut Option<R> }
    impl<I: It<Item: Try<Residual = R>>, R> It for G<'_, I, R> { type Item = <I::Item as Try>::Output; fn next(&mut self) -> Option<Self::Item> { match self.i.next()?.branch() { ControlFlow::Continue(x) => Some(x), ControlFlow::Break(r) => { *self.r = Some(r); None } } } }
    fn tp<I, T, R, F, U>(iter: I, mut f: F) -> Ch<I::Item, U> where I: It<Item: Try<Output = T, Residual = R>>, for<'a> F: FnMut(G<'a, I, R>) -> U, R: Residual<U> {
      let mut r = None; let s = G { i: iter, r: &mut r }; let v = f(s); match r { Some(r) => FromResidual::from_residual(r), None => Try::from_output(v) } }
    struct Sum(u32); impl Fr<u8> for Sum { fn fr<I: It<Item = u8>>(mut i: I) -> Sum { let mut s = 0; while let Some(x) = i.next() { s += x as u32; } Sum(s) } }
    struct N(u8, u8); impl It for N { type Item = Result<u8, u8>; fn next(&mut self) -> Option<Self::Item> { if self.0 == self.1 { return Some(Err(9)); } if self.0 == 0 { return None; } self.0 -= 1; Some(Ok(self.0)) } }
    pub fn main() { assert!(N(4, 100).tc::<Sum>().ok().unwrap().0 == 6); assert!(N(4, 2).tc::<Sum>().err() == Some(9)); }
}
mod d {
    mod io { pub type Result<T> = std::result::Result<T, u8>; pub fn f(x: u8) -> Result<u8> { if x > 1 { return Err(x); } let y = (|| -> Result<u8> { Ok(3) })()?; Result::Ok(y) } }
    pub fn main() { assert!(io::f(1) == Ok(3) && io::f(2) == Err(2)); }
}
fn main() { a::main(); b::main(); c::main(); d::main(); }
