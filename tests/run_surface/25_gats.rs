// Associated types with parameters.
trait Lend { type Item<'a> where Self: 'a; fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>; }
struct Win<'s> { s: &'s mut [i32], at: usize, n: usize }
impl<'s> Lend for Win<'s> {
    type Item<'a> = &'a mut [i32] where Self: 'a;
    fn next<'a>(&'a mut self) -> Option<&'a mut [i32]> { let i = self.at; self.at += 1; if i + self.n > self.s.len() { None } else { Some(&mut self.s[i..i + self.n]) } }
}
struct Up(u8);
impl Lend for Up { type Item<'x> = u8; fn next(&mut self) -> Option<Self::Item<'_>> { self.0 += 1; if self.0 > 3 { None } else { Some(self.0) } } }
fn count<L: Lend>(mut l: L) -> i32 { let mut n = 0; while let Some(_x) = l.next() { n += 1; } n }
fn each<L>(mut l: L, mut f: impl FnMut(L::Item<'_>)) where L: Lend { while let Some(x) = l.next() { f(x); } }
fn sum<L>(mut l: L) -> u32 where L: for<'a> Lend<Item<'a> = u8> { let mut n = 0; while let Some(x) = l.next() { n += x as u32; } n }

// With types.
trait Family { type Of<T>: Hold<T>; fn make<T>(t: T) -> Self::Of<T>; }
trait Hold<T> { fn get(self) -> T; fn len(&self) -> usize; }
struct One<T>(T); struct Two<T>(T, u8);
impl<T> Hold<T> for One<T> { fn get(self) -> T { self.0 } fn len(&self) -> usize { 1 } }
impl<T> Hold<T> for Two<T> { fn get(self) -> T { self.0 } fn len(&self) -> usize { 2 + self.1 as usize } }
struct F1; struct F2<X>(X);
impl Family for F1 { type Of<T> = One<T>; fn make<T>(t: T) -> One<T> { One(t) } }
impl<X> Family for F2<X> { type Of<U> = Two<U>; fn make<U>(t: U) -> Self::Of<U> { Two(t, 3) } }
fn build<F: Family>() -> (usize, char, i64) {
    let a: F::Of<char> = F::make('q');
    let b = F::make::<i64>(1 << 40);
    let c = <F as Family>::make(5u8);
    let n = a.len() + b.len() + c.len();
    let _: u8 = c.get();
    (n, a.get(), b.get())
}
struct Pair<F: Family> { a: F::Of<u8>, b: <F as Family>::Of<[u16; 2]> }

// With several parameters, constants, bounds and an impl with parameters.
trait Map { type Out<K: Copy, const N: usize> where K: PartialEq; fn go<K: Copy + PartialEq, const N: usize>(&self, k: K) -> Self::Out<K, N>; }
struct Arr<V>(V);
impl<V: Copy> Map for Arr<V> { type Out<K: Copy, const M: usize> = [(K, V); M] where K: PartialEq; fn go<K: Copy + PartialEq, const N: usize>(&self, k: K) -> [(K, V); N] { [(k, self.0); N] } }
fn thrice<M: Map>(m: &M) -> M::Out<char, 3> { m.go('c') }
// A default body and an associated constant next to it.
trait Wrap { type W<T>; const N: usize; fn w<T>(t: T) -> Self::W<T>; fn twice<T: Copy>(t: T) -> (Self::W<T>, Self::W<T>) { (Self::w(t), Self::w(t)) } }
impl Wrap for () { type W<T> = Option<T>; const N: usize = 7; fn w<T>(t: T) -> Option<T> { Some(t) } }
fn main() {
    let mut v = [1, 2, 3, 4];
    let mut w = Win { s: &mut v, at: 0, n: 2 };
    while let Some(x) = w.next() { x[1] += x[0]; }
    assert!(v == [1, 3, 6, 10]);
    assert!(count(Win { s: &mut v, at: 0, n: 3 }) == 2 && count(Up(0)) == 3 && sum(Up(0)) == 6);
    let mut t = 0;
    each(Up(0), |x| t += x * x);
    assert!(t == 14);
    assert!(build::<F1>() == (3, 'q', 1 << 40) && build::<F2<u8>>() == (15, 'q', 1 << 40));
    let p: Pair<F2<()>> = Pair { a: Two(7, 0), b: Two([8, 9], 0) };
    assert!(p.a.get() == 7 && p.b.get()[1] == 9);
    let o: <F1 as Family>::Of<&str> = One("x");
    assert!(o.get().len() == 1);
    assert!(thrice(&Arr(2u8)) == [('c', 2), ('c', 2), ('c', 2)] && Arr('v').go::<_, 1>(1.5) == [(1.5, 'v')]);
    assert!(<() as Wrap>::twice(3) == (Some(3), Some(3)) && <() as Wrap>::N == 7);
}
