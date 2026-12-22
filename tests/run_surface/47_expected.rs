// What is expected of the result of a call says what is expected of its arguments, and so which type parameters they have: the sizes of those are noted and compared with rustc's.
#![allow(dead_code, unused, static_mut_refs, unpredictable_function_pointer_comparisons)]
use std::cell::Cell; use std::ops::Deref;
trait T { fn f(&self) -> u32 { 1 } } impl T for u8 {} impl T for u16 {} impl<X: T + ?Sized> T for &X {}
struct W<X>(X); struct B<X: ?Sized>(u8, X); struct N<X> { a: X, b: u8 }
fn id<X>(x: X) -> X { x } fn w<X>(x: X) -> W<X> { W(x) } fn rf<X>(x: &X) -> &X { x } fn rq<X: ?Sized>(x: &X) -> &X { x } fn op<X>(x: Option<X>) -> W<Option<X>> { W(x) }
fn show<X>(x: X) -> X { p::<X>(); x } fn show2<X, Y>(x: X, y: Y) -> (Y, X) { p::<X>(); p::<Y>(); (y, x) }
fn same<X>(x: X, y: X) -> W<X> { p::<X>(); W(x) } fn bd<X: T>(x: X) -> W<X> { p::<X>(); W(x) } fn dup(x: u32) -> u32 { x * 2 } fn neg(x: u32) -> u32 { !x }
struct S(u8); impl Deref for S { type Target = u8; fn deref(&self) -> &u8 { &self.0 } }
impl<X> W<X> { fn new(x: X) -> Self { p::<X>(); W(x) } fn map<Y>(self, y: Y) -> W<(X, Y)> { p::<Y>(); W((self.0, y)) } fn get(self) -> X { self.0 } }
static mut LOG: ([usize; 8], usize) = ([0; 8], 0);
fn p<X>() { unsafe { let n = LOG.1; LOG.0[n] = std::mem::size_of::<X>(); LOG.1 += 1; } }
fn got(l: &[usize]) { unsafe { assert!(LOG.1 == l.len()); let mut i = 0; while i < l.len() { assert!(LOG.0[i] == l[i] || LOG.0[i] * 8 / std::mem::size_of::<usize>() == l[i]); i += 1; } LOG.1 = 0; } }
fn c1() { let c: W<&dyn T> = W::new(&1u8); }
fn c2() { let c: W<&[u8]> = W::new(&[1u8, 2]); }
fn c3() { let c: &dyn T = show(&1u8); }
fn c4() { let c: &[u8] = show(&[1u8]); }
fn c6() { let c: &[u8] = rq(&[1u8]); }
fn c8() { let c: W<Option<&dyn T>> = op(Some(&1u8)); }
fn c9() { let c: W<W<&dyn T>> = W::new(W::new(&1u8)); }
fn c10() { let c: W<fn(u32) -> u32> = W::new(dup); }
fn c11() { let c: W<[fn(u32) -> u32; 2]> = W::new([dup, neg]); }
fn c12() { let c: (&dyn T, &[u8]) = show2(&[1u8], &2u8); }
fn c13() { let c: W<(u8, &dyn T)> = W(1u8).map(&2u16); }
fn c14() { let c: W<&dyn T> = same(&1u8, &2u16); }
fn c15() { let c: W<&dyn T> = bd(&1u8); }
fn c16() { let c: u64 = show(1); }
fn c17() { let c: W<u64> = W::new(1); }
fn c18() { let c: u64 = show(1) as u64; }
fn c19() { let c: u64 = 5u64 + show(1); }
fn c21() { let s = S(1); let c: &u8 = show(&s); }
fn c22() { let s = S(1); let c: W<&u8> = W::new(&s); }
fn c23() { let mut x = 1u8; let c: W<&u8> = W::new(&mut x); }
fn c24() { let mut x = 1u8; let c: W<*const u8> = W::new(&x); }
fn c25() { let mut x = 1u8; let c: *const u8 = show(&mut x); }
fn c26() { let c: W<&dyn T> = if true { W::new(&1u8) } else { W::new(&2u16) }; }
fn c27() { let c: W<&dyn T> = match 1 { 1 => W::new(&1u8), _ => { W::new(&2u16) } }; }
fn c28() { let c: [W<&dyn T>; 2] = [W::new(&1u8), W::new(&2u16)]; }
fn c29() { let c: N<W<&dyn T>> = N { a: W::new(&1u8), b: show(3) }; }
fn c30() { fn g() -> W<&'static dyn T> { W::new(&1u8) } g(); }
fn c31() { fn g() -> W<&'static dyn T> { return W::new(&1u8); } g(); }
fn c32() { let mut c = W::new(&1u8 as &dyn T); c = W::new(&2u16); }
fn c33() { let c: Option<W<&dyn T>> = Some(W::new(&1u8)); }
fn c34() { let c: Option<&dyn T> = Some(1u8).as_ref().map(|x| x as &dyn T); let d: &B<dyn T> = &B(1, show(1u8)); }
fn c35() { let c: &B<[u8]> = show(&B(1, [1u8, 2])); }
fn c36() { let c: W<&B<dyn T>> = W::new(&B(1, 2u8)); }
fn c37() { let c: W<&dyn Fn(u32) -> u32> = W::new(&|x| x + 1); assert!((c.0)(3) != 77); }
fn c38() { let c: W<fn(u32) -> u32> = W::new(|x| x + 1); assert!((c.0)(3) != 77); }
fn c39() { let c: Result<W<&dyn T>, u8> = Ok(W::new(&1u8)); }
fn c40() { let c: u8 = *show(&1); }
fn c41() { let c: bool = show(1u8) == 1; }
fn c43() { let c: W<&dyn T> = W::<&dyn T>::new(&1u8); }
fn c44() { let c: W<&dyn T> = loop { break W::new(&1u8) }; }
fn c45() { let c = |x: u8| -> W<&'static dyn T> { W::new(&1u8) }; c(1); }
fn c46() { let c: &dyn T = &show(1u8); }
fn c47() { let c: Cell<&dyn T> = Cell::new(&1u8); c.set(show(&2u16)); }
fn c48() { let c: *const u8 = show(&1u8); }
fn c49() { let c: *const u8 = &show(1); }
fn c50() { let c: W<&dyn T> = W::new(show(&1u8)); }
fn c51() { let c: &dyn T = W::new(&1u8).get(); }
fn c52() { let c: W<&dyn T> = W::new(return); }
fn c53() { let c: (W<&dyn T>, u8) = (W::new(&1u8), show(2)); }
fn c54() { let c: W<&dyn T> = W::new({ let a = 1; &1u8 }); }
fn c55() { let c: W<Option<fn(u32) -> u32>> = op(Some(dup)); }
fn c56() { let c: W<Option<&[u8]>> = W::new(None); }
fn c57() { const C: W<&(dyn T + Sync)> = W(&1u8); const fn nw<X>(x: X) -> W<X> { W(x) } const D: W<&dyn T> = nw(&1u8); static E: W<&(dyn T + Sync)> = nw(&1u8); assert!(D.0.f() + E.0.f() != 77); }
fn c58() { let c: fn(u32) -> u32 = show(dup); }
fn c59() { let c: usize = show(&[1u8] as &[u8]).len(); }
fn c60() { let c: &dyn T = show2(1, &1u8).0; }
fn c61() { let mut a = [W::new(&1u8 as &dyn T)]; a[0] = W::new(&2u16); a[show(0)].0.f(); }
fn c62() { let c: i32 = -show(1); let d: u8 = !show(1); let e: bool = !show(true); }
fn c63() { let c: u8 = 1 << show(1); }
fn c64() { let c: W<&u8> = w(show(&&&1u8)); }
fn c65() { let c: &u8 = id(show(&mut 1u8)); }
fn c66() { let c: W<&dyn Fn(u32) -> u32> = same(&|x| x + 1, &|y| y * 2); }
fn c67() { let c: &B<dyn Fn(u32) -> u32> = &B(1, |x| x + 1); assert!((c.1)(1) == 2); }
fn c68() { let c: u8 = 1u8 + show(&2u8); let d = 1u8 + show(2); let a: &[u8] = &[1]; let b = [1u8]; assert!(a == rq(&b[..])); }
fn c69() { let c: W<&mut dyn T> = W::new(&mut 1u8); }
fn c70() { let mut s = S(2); let c: W<&dyn T> = W::new(&mut s.0); }
fn c71() { let c: W<(fn(u32) -> u32, &[u8])> = W::new((dup, &[1u8])); }
fn c72() { let c: W<&dyn T> = if true { return } else { W::new(&1u8) }; }
fn c73() { let c: W<&dyn T> = (W::new(&1u8)); }
fn c74() { let c: W<&dyn T> = unsafe { W::new(&1u8) }; }
fn c75() { let c: W<W<&[u8]>> = w(w(&[1u8])); }
fn c76() { let f: fn(&'static u8) -> W<&'static dyn T> = |x| W::new(x); f(&3); }
fn c78() { fn h<X, Y>(x: X, f: fn(X) -> Y) -> W<Y> { W(f(x)) } let c: W<&dyn T> = h(&1u8, |x| x); }
fn c79() { fn h<X, F: Fn(X) -> X>(x: X, f: F) -> W<X> { W(f(x)) } let c: W<&dyn T> = h(&1u8, |x| { x.f(); x }); }
fn c82() { let c: &u8 = if true { show(&1) } else { show(&S(3)) }; }
fn c83() { let c: W<&u8> = match 1 { 1 => W::new(&S(1)), _ => W::new(&2) }; }
fn c87() { let c: Option<&dyn T> = None.or(Some(&2u8)); }
fn c88() { let c: [&dyn T; 2] = show([&1u8, &2u16]); }
fn c89() { let c: W<[&dyn T; 2]> = W::new([&1u8, &2u16]); }
fn c90() { let c: &[&dyn T] = show(&[&1u8, &2u16]); }
fn c91() { let c: Option<&dyn T> = match Some(1u8) { Some(ref x) => show(Some(x)), None => None }; }
fn c93() { let c: W<f32> = W::new(show(1.5)); let d: W<u64> = W::new({ let x = 5; x }); }
fn c94() { let c: W<*const [u8]> = W::new(&[1u8, 2]); }
fn c95() { let c: W<*mut u8> = W::new(&mut 2); }
fn c96() { let c: Option<&u8> = W(&S(3)).get().0.checked_add(1).as_ref().map(|x| &7); }
fn c97() { let c: *const dyn T = show(&1u8); }
fn c98() { let c: W<unsafe fn(u32) -> u32> = W::new(dup); }
fn c100() { let a = &1u8; let s = S(1); assert!(a == rf(&1)); assert!(*a == *show(&1)); }
fn c101() { let a: &dyn T = &1u8; let c: bool = a.f() == show(1); let d = [1u8, 2] == show([1, 2]); let e = Some(1u8) == show(Some(1)); assert!(c && d && e); }
fn c102() { let mut a = 5u8; a += show(&2u8); a = a * show(&2u8) - show(1); a <<= show(1u32); assert!(a == 26); }
fn c103() { let x = 5u8; let c: W<&u8> = W::new(if true { &x } else { &S(3) }); }
fn c104() { let r: std::ops::Range<u8> = show(1)..show(2); let c: [u8; 2] = [show(1), show(2)]; let d: [u8; 3] = [show(1); 3]; }
fn c105() { let c: W<&dyn T> = { let q = 1; match q { 1 => { W::new(&1u8) } _ => return } }; }
fn c106() { let c: &dyn T = { rq(&1u8) }; let d: &dyn T = (rq(&1u8)); let e: &[u8] = &*rq(&[1u8]); }
fn c108() { fn t<X: T + ?Sized>(x: &X) -> &X { x } let c: &dyn T = t(&1u8); let d: &dyn T = t(c); }
fn main() {
    c1(); got(&[16]); c2(); got(&[16]); c3(); got(&[16]); c4(); got(&[16]); c6(); got(&[]);
    c8(); got(&[]); c9(); got(&[16, 16]); c10(); got(&[8]); c11(); got(&[16]); c12(); got(&[16, 16]);
    c13(); got(&[16]); c14(); got(&[16]); c15(); got(&[16]); c16(); got(&[8]); c17(); got(&[8]);
    c18(); got(&[4]); c19(); got(&[8]); c21(); got(&[8]); c22(); got(&[8]); c23(); got(&[8]);
    c24(); got(&[8]); c25(); got(&[8]); c26(); got(&[16]); c27(); got(&[16]); c28(); got(&[16, 16]);
    c29(); got(&[16, 1]); c30(); got(&[16]); c31(); got(&[16]); c32(); got(&[16, 16]); c33(); got(&[16]);
    c34(); got(&[1]); c35(); got(&[16]); c36(); got(&[16]); c37(); got(&[16]); c38(); got(&[8]);
    c39(); got(&[16]); c40(); got(&[8]); c41(); got(&[1]); c43(); got(&[16]); c44(); got(&[16]);
    c45(); got(&[16]); c46(); got(&[1]); c47(); got(&[16]); c48(); got(&[8]); c49(); got(&[1]);
    c50(); got(&[16, 16]); c51(); got(&[8]); c52(); got(&[]); c53(); got(&[16, 1]); c54(); got(&[16]);
    c55(); got(&[]); c56(); got(&[16]); c57(); got(&[]); c58(); got(&[8]); c59(); got(&[16]);
    c60(); got(&[4, 8]); c61(); got(&[16, 16, 8]); c62(); got(&[4, 1, 1]); c63(); got(&[4]); c64(); got(&[8]);
    c65(); got(&[8]); c66(); got(&[16]); c67(); got(&[]); c68(); got(&[8, 1]); c69(); got(&[16]);
    c70(); got(&[16]); c71(); got(&[24]); c72(); got(&[]); c73(); got(&[16]); c74(); got(&[16]);
    c75(); got(&[]); c76(); got(&[16]); c78(); got(&[]); c79(); got(&[]); c82(); got(&[8]);
    c83(); got(&[8]); c87(); got(&[]); c88(); got(&[32]); c89(); got(&[32]); c90(); got(&[16]);
    c91(); got(&[16]); c93(); got(&[4, 4, 8]); c94(); got(&[16]); c95(); got(&[8]); c96(); got(&[]);
    c97(); got(&[16]); c98(); got(&[8]); c100(); got(&[8]); c101(); got(&[4, 2, 2]); c102(); got(&[8, 8, 1, 4]);
    c103(); got(&[8]); c104(); got(&[1, 1, 1, 1, 1]); c105(); got(&[16]); c106(); got(&[]); c108(); got(&[]);
}
