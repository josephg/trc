// What a constant pointer points to is the thing itself, not a copy: `&K[0]` where `const K: &[..] = &STATIC;`.
use std::sync::atomic::{AtomicU8, Ordering::*};
static X: [AtomicU8; 2] = [AtomicU8::new(1), AtomicU8::new(2)]; const R: &[AtomicU8; 2] = &X; const Q: &[AtomicU8] = &X; const T: (&AtomicU8, u8) = (&X[1], 3);
static P: (u8, [u32; 3]) = (1, [2, 3, 4]); const K: &(u8, [u32; 3]) = &P; const SLICE: &[i32] = &[5, 6]; const KK: &&(u8, [u32; 3]) = &K; const ONE: usize = 1;
struct S { a: AtomicU8, b: &'static AtomicU8, c: [&'static [AtomicU8; 2]; 2] } static Y: S = S { a: AtomicU8::new(1), b: &X[0], c: [&X; 2] }; const SY: &S = &Y;
struct G<T>(T); impl<T: 'static> G<T> { const Z: &'static [Option<T>; 2] = &[None, None]; const A: [Option<T>; 2] = [None, None]; }
fn same<A, B>(a: &A, b: &B) -> bool { a as *const A as usize == b as *const B as usize }
fn generic<T: 'static>() { let z = G::<T>::Z; assert!(same(&G::<T>::Z[1], &z[1]) && same(&<G<T>>::Z[0], z)); let a: &'static Option<T> = &G::<T>::A[1]; assert!(a.is_none()); }
const fn get(a: &'static [AtomicU8; 2]) -> &'static AtomicU8 { &a[1] }
fn long<'a>() -> (&'static AtomicU8, &'static u32, &'static u8) { (&R[1], &K.1[2], &[7u8, 8][1]) }
fn main() {
    R[0].store(5, Relaxed); assert!(X[0].load(Relaxed) == 5); (&R[1]).store(6, Relaxed); assert!(X[1].load(Relaxed) == 6);
    let r = &Q[0]; r.store(7, Relaxed); assert!(X[0].load(Relaxed) == 7); let t = &T.0; t.store(9, Relaxed); assert!(X[1].load(Relaxed) == 9);
    let r = &R[ONE]; r.store(10, Relaxed); assert!(X[1].load(Relaxed) == 10 && same(r, &X[1])); let r = &(*R)[0]; r.store(11, Relaxed); assert!(X[0].load(Relaxed) == 11);
    assert!(same(&K.1[1], &P.1[1]) && same(&(&K).1, &P.1) && same(&K.0, &P.0) && same(&KK.1[2], &P.1[2]) && same(&(**KK).1, &P.1) && same(&*K, &P));
    assert!(core::ptr::eq(&SLICE[0], SLICE.as_ptr())); let s = &SLICE[1]; assert!(s as *const i32 == unsafe { SLICE.as_ptr().add(1) }); let n = 1; assert!(same(&SLICE[n], s));
    let a = &SY.a; a.store(20, Relaxed); assert!(Y.a.load(Relaxed) == 20); let b = &SY.b; b.store(21, Relaxed); let c = &SY.c[1][1]; c.store(22, Relaxed); assert!(X[0].load(Relaxed) == 21 && X[1].load(Relaxed) == 22);
    match Q[0] { ref x => x.store(30, Relaxed) } let ref y = R[1]; y.store(31, Relaxed); if let S { a: ref a, .. } = *SY { a.store(32, Relaxed); } assert!(X[0].load(Relaxed) == 30 && X[1].load(Relaxed) == 31 && Y.a.load(Relaxed) == 32);
    match SY.c { [ref p, _] => p[0].store(33, Relaxed) } match K.1 { [_, ref m, _] => assert!(same(m, &P.1[1])) } assert!(X[0].load(Relaxed) == 33);
    get(R).store(34, Relaxed); assert!(X[1].load(Relaxed) == 34); let l = long(); l.0.store(35, Relaxed); assert!(X[1].load(Relaxed) == 35 && *l.1 == 4 && *l.2 == 8);
    let w = &&K.1[1]; assert!(same(*w, &P.1[1])); let f = || &R[0]; f().store(36, Relaxed); assert!(X[0].load(Relaxed) == 36);
    generic::<u8>(); generic::<&'static str>(); generic::<[u64; 3]>();
}
