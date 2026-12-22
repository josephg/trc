// Bounds that follow from others, where the checks of well-formed items could want too much.
trait Op where Self::Out: Copy { type Out; fn out(&self) -> Self::Out; }
fn two<T: Op>(x: T::Out) -> (T::Out, T::Out) { (x, x) }
impl Op for u8 { type Out = u16; fn out(&self) -> u16 { *self as u16 + 1 } }
trait A { type U: Copy; }
trait B where <Self::V as A>::U: Copy { type V: A; fn n(&self) -> u8 { 5 } }
impl A for u8 { type U = i8; } impl B for u8 { type V = u8; }
trait Seq<I, S: Seq<I, S>> { fn n(&self) -> u8 { 3 } }
trait Base { type N; }
trait Walk<G: Base, S: Walk<G, S>>: Seq<G::N, S> { fn m(&self) -> u8 { self.n() } fn o(&self) -> u8 where G: Copy; }
impl Base for u8 { type N = u16; } impl Seq<u16, u8> for u8 {} impl Walk<u8, u8> for u8 { fn o(&self) -> u8 { Walk::<u8, u8>::m(self) } }
trait K<T> { fn k(&self) -> u8 { 7 } }
trait M: Sized where u8: K<Self> { fn m(self) -> u8 { 1u8.k() } }
impl K<i32> for u8 {} impl M for i32 {}
fn needs<T: M>(t: T) -> u8 where u8: K<T> { t.m() }
trait Lend { type Item<'a> where Self: 'a; fn each<F>(self, f: F) -> F where Self: Sized, for<'a> Self::Item<'a>: In<'a, Self::Item<'a>> { f } }
trait In<'a, F>: Sized where F: Fo<Self> {}
trait Fo<T> {}
impl Lend for i8 { type Item<'a> = &'a u8; } impl<'a> In<'a, &'a u8> for &'a u8 {} impl<'a> Fo<&'a u8> for &'a u8 {}
trait P: Copy {} trait C: P {} impl<T: Copy> P for T where T: C {} impl<T: Copy> C for T {}
fn c<T: C>(t: T) -> (T, T) { (t, t) }
trait W { type A where Self: Copy; type B<X> where X: Clone, Self: Sized; }
impl<T: Copy> W for (T,) { type A = u8 where Self: Copy; type B<X> = [X; 2] where X: Clone; }
struct S<T: Copy>(T); type Al<T> = S<T>; type Al2 = Al<u8>;
static Q: Option<Al2> = Some(S(4));
fn main() {
    assert!(two::<u8>(1u8.out()) == (2, 2) && 1u8.n1() == 5 && Walk::<u8, u8>::o(&1u8) == 3 && needs(4i32) == 7 && 3i8.each(6) == 6 && c(2) == (2, 2));
    let x: <(u8,) as W>::B<i8> = [1, 2]; let y: <(u8,) as W>::A = 3;
    let z = Al::<i8> { 0: 5 }; let w = Al2 { 0: 9 };
    assert!(x[1] == 2 && y == 3 && z.0 == 5 && w.0 == 9 && Q.as_ref().map_or(0, |s| s.0) == 4);
}
trait N1: B { fn n1(&self) -> u8 { B::n(self) } } impl<T: B> N1 for T {}
trait Fsm { type C; }
struct Ctx<'a, T: Fsm>(&'a mut T::C);
struct Build<T>(T);
impl<T> Build<T> { fn on<F: Fn(&mut Ctx<'_, T>)>(&self, _f: F) -> u8 { 1 } fn on2<F>(&self, _f: F) where F: for<'a> FnOnce(Ctx<'a, T>) {} }
