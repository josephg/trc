// A parameter that occurs in a trait object, and an alias inside of a `>>`.
trait Q<A> { fn q(&self) -> u8 { 1 } } impl<T> Q<T> for u8 {} impl<T> dyn Q<T> { fn z(&self) -> u8 { self.q() + 1 } }
trait K { fn k(&self) -> u8; } impl<T> K for &dyn Q<T> { fn k(&self) -> u8 { self.q() + 5 } }
struct S<T: 'static>(&'static dyn Fn(T) -> u8); struct I<'a, T>(&'a mut dyn Iterator<Item = T>);
trait W<T: ?Sized> { fn u() -> u8; } impl<T> W<dyn Fn(T)> for u8 { fn u() -> u8 { 3 } }
trait Al<N> { type B; type C where N: Copy; } struct D; impl<N> Al<N> for D { type B = Option<N>; type C = () where N: Copy; }
struct M<N, O>(N, O); type Mx<N> = M<N, Own<N>>; type Own<N> = <D as Al<N>>::B; type Id<T> = Option<T>; type F<T> = Id<Id<Id<T>>>;
fn f(x: M<u8, Id<Own<u8>>>) -> u8 { x.1.unwrap().unwrap() + x.0 }
fn main() {
    let x: &dyn Q<u16> = &3u8; assert!(x.z() == 2 && x.k() == 6); let s = S(&|x: u16| x as u8); assert!((s.0)(5) == 5);
    assert!(<u8 as W<dyn Fn(u64)>>::u() == 3); let mut r = 4..6; assert!(I(&mut r).0.next() == Some(4));
    let m: Mx<u8>= M(1, Some(2)); let y: F<u8>= Some(Some(Some(7))); assert!(m.0 == 1 && y.unwrap().unwrap() == Some(7) && f(M(3, Some(Some(4)))) == 7);
}
