// Fns with a `?Sized` parameter in constants: they need the length, or the vtable. And constants repeated no times, which are never made.
use std::{mem, ptr};
trait N { fn n(&self) -> usize; } impl N for u64 { fn n(&self) -> usize { *self as usize } }
struct S<T: ?Sized> { a: u16, t: T }
const fn sv<T: ?Sized>(x: *const T) -> usize { unsafe { mem::size_of_val(&*x) } }
const fn both<T: ?Sized>(x: &T) -> (usize, usize) { (sv(x), mem::align_of_val(x)) }
const fn same<T: ?Sized>(x: &T) -> &T { x }
const A: usize = sv(ptr::slice_from_raw_parts(0x100 as *const u8, 5));
const B: (usize, usize) = both(&[1u32, 2, 3] as &[u32]);
const C: (usize, usize) = both("four");
const D: (usize, usize) = both(&S { a: 1, t: [1u8, 2, 3] } as &S<[u8]>);
const E: &str = same("text");
const F: &[u16] = same(&[7, 8, 9]);
const G: (usize, usize) = both(&5u64 as &(dyn N + Sync));
const H: &(dyn N + Sync) = same(&6u64 as &(dyn N + Sync));
static mut DROPS: usize = 0;
struct P; impl Drop for P { fn drop(&mut self) { unsafe { DROPS += 1; } } }
const K: P = P; struct T; impl T { const K: P = P; }
fn times<const N: usize>() { let _x = [K; N]; let _y = [const { P }; N]; }
fn main() {
    assert!(A == 5); assert!(B.0 == 12 && B.1 == 4); assert!(C.0 == 4 && C.1 == 1); assert!(D.0 == 6 && D.1 == 2);
    assert!(E.len() == 4 && F.len() == 3 && F[2] == 9); assert!(G.0 == 8 && G.1 == mem::align_of::<u64>()); assert!(H.n() == 6);
    { let _a = [K; 0]; let _b = [T::K; 0]; let _c = [const { P }; 0]; times::<0>(); } assert!(unsafe { DROPS } == 0);
    { let _a = [P; 0]; } assert!(unsafe { DROPS } == 1);
    { let _a = [K; 2]; times::<2>(); } assert!(unsafe { DROPS } == 7);
}
