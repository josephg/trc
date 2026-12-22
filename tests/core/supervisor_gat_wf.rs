trait M { fn n(&self) -> u32 { 1 } } #[derive(Clone)] struct P<T: Clone>(T); impl<T: Clone> M for P<T> {} struct Q<const N: usize>; impl<const N: usize> M for Q<N> { fn n(&self) -> u32 { N as u32 } }
trait F { type O<T: Clone>: M; type A<const N: usize>: M; type W<T> where T: Copy; } struct X; impl F for X { type O<T: Clone> = P<T>; type A<const N: usize> = Q<N>; type W<T> = P<T> where T: Copy; }
struct Y<U>(U); impl<U: Clone> F for Y<U> { type O<T: Clone> = P<(T, U)>; type A<const N: usize> = Q<N>; type W<T> = P<Option<T>> where T: Copy; }
fn main() { let a: <X as F>::O<u8> = P(1); let b: <X as F>::A<4> = Q; let c: <Y<u8> as F>::O<char> = P(('a', 2)); assert!(a.n() + b.n() + c.n() == 6); let d: <Y<u8> as F>::W<u8> = P(Some(3)); assert!(d.0 == Some(3)); }
