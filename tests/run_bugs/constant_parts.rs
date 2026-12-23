// Operators on parts of borrowed constants, by the type of the part.
#![allow(warnings)]
use std::marker::PhantomData as Ph;
struct A<T: ?Sized>(T); struct G<X, Y> { x: X, y: Y } struct N<T>(T, u8); #[derive(Clone, Copy)] enum C { A = 3, B = 9 } trait Tr { const K: i64; const P: (u8, [u16; 3]); } impl Tr for u8 { const K: i64 = 5; const P: (u8, [u16; 3]) = (1, [2, 3, 4]); }
const KG: G<u8, (i32, f64)> = G { x: 1, y: (2, 2.5) }; const KN: N<N<i16>> = N(N(7, 1), 2); const KE: C = C::B; const KR: &(i32, u8) = &(3, 4); const KF: f64 = 0.5; const KB: bool = true; const KC: char = 'k'; const I: usize = 2; struct W<const M: usize>; impl<const M: usize> W<M> { const A: [u32; 3] = [M as u32; 3]; }
#[inline(never)] fn a() -> (&'static u8, &'static i32, &'static f64, &'static i16) { (&(KG.x + 1), &(KG.y.0 * 3), &(KG.y.1 / KF), &(KN.0.0 - 1)) }
#[inline(never)] fn b() -> (&'static i32, &'static i32, &'static bool, &'static bool) { (&(G { x: 5, y: 'a' }.x + 1), &(N(N(8, 1), 2).0.0 % 3), &!KB, &(KC == 'k')) }
#[inline(never)] fn c() -> (&'static i32, &'static u16, &'static i64, &'static u32) { (&(KE as i32 + 1), &(<u8 as Tr>::P.1[I] + 1), &-<u8 as Tr>::K, &(W::<7>::A[I] / 2)) }
#[inline(never)] fn d() -> (&'static usize, &'static i32, &'static [i32], &'static f64) { (&([[1usize, 2], [3, 4]][1][0] << 2), &((1, (2, 3)).1.1 + 1), &[KG.y.0 + 1, 4 / 2, I as i32 - 2][..], &(-KF * 2.0)) }
#[inline(never)] fn e<T: Tr>() -> (&'static i64, &'static u16, &'static bool) { (&(T::K + 1), &(T::P.1[0] * 2), &(T::K > 4)) }
#[inline(never)] fn f() -> (&'static u8, &'static i32, &'static u64) { (&{ G { x: 3u8, y: () } }.x, &(match 1 { _ => (6, 7) }.1 + 1), &(unsafe { N(9u64, 1) }.0 - 1)) }
#[inline(never)] fn over(n: u64) -> u64 { let x = [n; 90]; let mut s = 0; for i in x.iter() { s += *i; } s }
struct V(i32); impl std::ops::Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0) } } impl std::ops::Neg for V { type Output = V; fn neg(self) -> V { V(-self.0) } } const KV: V = V(4); const NV: N<V> = N(V(5), 1);
fn ff() -> impl Copy { 5u8 } trait Mm { fn m(&self) -> u8 { 3 } } impl<F: Fn() -> R, R> Mm for (F, Ph<R>) {}
fn main() { let r = (a(), b(), c(), d(), e::<u8>(), f()); over(77);
  assert!(*r.0.0 == 2 && *r.0.1 == 6 && *r.0.2 == 5.0 && *r.0.3 == 6); assert!(*r.1.0 == 6 && *r.1.1 == 2 && !*r.1.2 && *r.1.3); assert!(*r.2.0 == 10 && *r.2.1 == 5 && *r.2.2 == -5 && *r.2.3 == 3);
  assert!(*r.3.0 == 12 && *r.3.1 == 4 && r.3.2[0] == 3 && r.3.2[2] == 0 && *r.3.3 == -1.0); assert!(*r.4.0 == 6 && *r.4.1 == 4 && *r.4.2); assert!(*r.5.0 == 3 && *r.5.1 == 8 && *r.5.2 == 8);
  let x = &(KV + V(1)); let y = &-KV; let z = &(NV.0 + KV); let w = &(N(V(1), 2).0 + V(2)); let v = &-(V(3)); assert!(x.0 == 5 && y.0 == -4 && z.0 == 9 && w.0 == 3 && v.0 == -3);
  let p = &(&A([2, 3]) as &A<[i32]>).0 as *const [i32] as *const i32; assert!(unsafe { *p.add(1) } == 3); let q = &&(&A([4, 5]) as &A<[i32]>).0; assert!(q[1] == 5); assert!((&(ff, Ph)).m() == 3); assert!((KR.0 + 1, KR.1 as i32) == (4, 4)); }
