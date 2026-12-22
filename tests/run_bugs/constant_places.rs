// Places behind constant pointers, compared by address, in every way to borrow.
#![allow(warnings)]
use std::ptr::{eq, addr_of}; struct P { a: i32, b: [i32; 3], c: (u8, [u16; 2]) }
macro_rules! m { ($e:expr) => { $e } } macro_rules! ck { ($n:expr, $a:expr, $b:expr) => { { let (a, b) = ($a, $b); if !eq(a, b) { unsafe { putchar(65 + $n as i32); } } } } }
static R: [i32; 3] = [1, 2, 3]; static S: P = P { a: 1, b: [4, 5, 6], c: (7, [8, 9]) }; const K: &[i32; 3] = &R; const L: &P = &S; const M: &[i32] = &R; const N: &&P = &L; const I: usize = 1;
struct T; impl T { const Q: &'static P = &S; } trait Z { const Y: &'static [i32; 3]; } impl Z for T { const Y: &'static [i32; 3] = &R; } fn g<X: Z>(n: u32) { ck!(n, &X::Y[1], &R[1]); let ref r = X::Y[2]; ck!(n + 1, r, &R[2]); }
extern "C" { fn putchar(c: i32) -> i32; } fn id<X>(x: X) -> X { x }
fn main() {
  ck!(0, &K[1], &R[1]); ck!(1, &L.a, &S.a); ck!(2, &L.b[1], &S.b[1]); ck!(3, &M[1], &R[1]); ck!(4, &N.c.1[1], &S.c.1[1]); ck!(5, &(K[1]), &R[1]); ck!(6, m!(&K[I]), &R[I]); ck!(7, &m!(K)[1], &R[1]); ck!(8, &m!(K[1]), &R[1]);
  ck!(9, *&&K[1], &R[1]); ck!(10, &(*K)[1], &R[1]); ck!(11, &(*L).c.1, &S.c.1); ck!(12, &T::Q.b, &S.b); ck!(13, &<T as Z>::Y[0], &R[0]); g::<T>(14);
  let ref r = K[1]; ck!(16, r, &R[1]); let ref r = L.b; ck!(17, r, &S.b); match K[2] { ref r => ck!(18, r, &R[2]) } match *L { P { ref a, .. } => ck!(19, a, &S.a) } let P { ref b, .. } = *L; ck!(20, b, &S.b); let (ref r, _) = L.c; ck!(21, r, &S.c.0);
  ck!(22, K[1..].as_ptr(), &R[1]); ck!(23, L.b.iter().next().unwrap(), &S.b[0]); ck!(24, K.iter().next().unwrap(), &R[0]); ck!(25, L.b.as_ptr(), &S.b[0]); ck!(26, id(&L.b)[2..].as_ptr(), &S.b[2]); ck!(27, &raw const K[1], &R[1]); ck!(28, addr_of!(L.b[1]), &S.b[1]);
  ck!(29, (&K[1], 2).0, &R[1]); ck!(30, [&K[1], &K[2]][1], &R[2]); ck!(31, Some(&L.a).unwrap(), &S.a); ck!(32, unsafe { &L.a }, &S.a); ck!(33, (const { &K[1] }), &R[1]); ck!(34, &{ K }[1], &R[1]); ck!(35, &K[0 + 1], &R[1]); let i = 1; ck!(36, &K[i], &R[1]); ck!(37, &L.b[..][1], &S.b[1]); ck!(38, K as *const _ as *const i32, &R[0]);
  match K { [_, r, _] => ck!(39, r, &R[1]) } match L { P { b: [x, ..], .. } => ck!(40, x, &S.b[0]) } if let [ref x, ..] = *M { ck!(41, x, &R[0]); } ck!(42, &(&K)[1], &R[1]); 
  let f = || &L.b[2]; ck!(44, f(), &S.b[2]); ck!(45, K.last().unwrap(), &R[2]); ck!(46, *&(&K[1]), &R[1]); ck!(47, &*&K[1], &R[1]); ck!(48, &(**N).a, &S.a);
  unsafe { putchar(10); } }
