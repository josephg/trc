// Associated types with a where clause behind them, parameters that only occur behind projections and objects, bounds that name types without a size.
#![allow(warnings)] trait T { type A where u32: Copy; type B; } impl T for u8 { type A = i32 where u32: Copy; type B = [u8; 2] where; } impl<X: Copy> T for (X,) { type A = u8 where u32: Copy; type B = X where X: Copy, X: Clone; }
struct S<T: Q + 'static>(&'static dyn Fn(&mut T::A)); trait Q { type A; } struct R<T>(*mut R<T>); struct M<T: 'static>(&'static dyn Fn(T) -> T); struct K<T: 'static>(Option<&'static mut K<T>>);
fn it(x: &mut impl Iterator<Item = str>) -> usize { 3 } trait D2 { type O: ?Sized; fn o(&self) -> &Self::O; } impl D2 for u8 { type O = [u8]; fn o(&self) -> &[u8] { &[1, 2] } } fn g<X: D2<O = [u8]>>(x: X) -> usize { x.o().len() }
fn main() { let x: <(u8,) as T>::B = 3; assert!(x == 3 && g(1u8) == 2); let s: S<Z> = S(&|x| *x += 1); let mut n = 1; (s.0)(&mut n); assert!(n == 2); } struct Z; impl Q for Z { type A = i32; }
