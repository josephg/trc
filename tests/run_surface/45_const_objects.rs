// References to objects in constants: checked as rustc does (E0080), by the type that the vtable is for.
use std::mem::{size_of_val, ManuallyDrop};
trait T { fn f(&self) -> u32; fn g(&self) -> u32 { 7 } }
trait U: T { fn u(&self) -> u32 { 100 + self.f() } }
trait G2<X> { fn h(&self, x: X) -> u32; }
struct A(u8, u32); struct Z; #[repr(align(32))] struct Al(u8);
impl T for A { fn f(&self) -> u32 { self.1 + self.0 as u32 } }
impl T for Z { fn f(&self) -> u32 { 1 } fn g(&self) -> u32 { 2 } }
impl T for bool { fn f(&self) -> u32 { *self as u32 } }
impl T for u64 { fn f(&self) -> u32 { *self as u32 } }
impl T for Al { fn f(&self) -> u32 { self.0 as u32 } }
impl U for A {} impl U for Al { fn u(&self) -> u32 { 5 } }
impl G2<u8> for A { fn h(&self, x: u8) -> u32 { x as u32 } } impl G2<u16> for A { fn h(&self, x: u16) -> u32 { x as u32 * 2 } }
struct W<X: ?Sized> { a: u16, b: X }
#[repr(C)] struct Q<X: ?Sized> { a: u8, w: W<X> }
#[repr(C, packed)] struct P<X: ?Sized> { a: u8, b: ManuallyDrop<X> }
const C: &dyn T = &A(1, 2);
const D: &dyn T = &Z;
const E: [&dyn T; 3] = [&A(3, 4), &Z, &true];
static S: &(dyn T + Sync) = &A(5, 6);
const F: &W<dyn T> = &W { a: 9, b: A(7, 8) };
const G: Option<&dyn T> = None;
const H: &dyn Fn(u32) -> u32 = &|x| x + 1;
fn k(x: u32) -> u32 { x * 2 }
const I: &dyn Fn(u32) -> u32 = &k;
const J: *const dyn T = &A(1, 1);
const K: &W<dyn T> = &W { a: 1, b: 9u64 };
const L: &Q<dyn U> = &Q { a: 1, w: W { a: 2, b: Al(5) } };
const M: &Q<dyn T> = &Q { a: 1, w: W { a: 2, b: true } };
const N: &[&W<dyn T>] = &[&W { a: 1, b: Z }, K];
const O: &P<dyn T> = &P { a: 4, b: ManuallyDrop::new(8u64) };
static R: ManuallyDrop<&(dyn T + Sync)> = ManuallyDrop::new(&Al(6) as &(dyn T + Sync));
const V: &dyn U = &A(1, 9);
const X: &dyn T = V;
const Y: (&dyn G2<u8>, &dyn G2<u16>) = (&A(0, 0), &A(0, 0));
const AA: &(dyn Send + Sync) = &3u8;
const fn as_dyn<B: T>(b: &B) -> &dyn T { b }
const AB: &dyn T = as_dyn(&A(2, 2));
fn main() {
    assert_eq!((C.f(), C.g(), D.f(), D.g()), (3, 7, 1, 2));
    let mut n = 0; for e in E { n = n * 10 + e.f() * 10 + e.g(); } assert_eq!(n, 7837);
    assert_eq!((S.f(), F.a, F.b.f(), G.is_none()), (11, 9, 15, true));
    assert_eq!((H(1), I(4), unsafe { (*J).f() }), (2, 8, 2));
    assert_eq!((K.b.f(), L.w.b.f(), L.w.b.u(), M.w.b.f(), N[0].b.f(), N[1].b.f(), R.f()), (9, 5, 5, 1, 1, 9, 6));
    assert_eq!((size_of_val(K), size_of_val(L), size_of_val(M), size_of_val(N[0]), size_of_val(O), size_of_val(AA)), (16, 96, 6, 2, 9, 1));
    assert_eq!((K.a, L.a as u16 + L.w.a, M.a as u16 + M.w.a, O.a), (1, 3, 3, 4));
    assert_eq!((V.u(), V.f(), X.f(), Y.0.h(3), Y.1.h(3), AB.f()), (110, 10, 10, 3, 6, 4));
}
