// Close to errors: bounds that traits ask for, defaults, names of variants, break in conditions, never behind a reference.
use std::marker::PhantomData;
trait M<T: Copy> { fn m(&self, _: T) {} } trait Sup { type A; } trait Mid<T>: Sup where T: Clone, Self::A: Sized { }
struct Q; impl<T: Copy> M<T> for Q {} impl Sup for Q { type A = u8; } impl<T: Clone> Mid<T> for Q {}
fn b<T, U: Copy>(t: T, u: U) where T: M<U> { t.m(u) } fn c<T: Mid<U>, U>(_: T, _: U) where U: Clone {} struct Bx<T: M<u8>>(T); trait Tq<U: Copy>: M<U> {}
struct Foo<T = u8, U = (T, T), V = PhantomData<U>> { a: T, b: U, c: V } trait D<R = Self> { fn d(&self, _: R) {} } impl D for u8 {} trait D2<A, B = Vecs<A>> { fn e(&self, _: A, _: B) {} } struct Vecs<T>(T); impl D2<u8> for u8 {}
struct K<T, const N: usize = 3>([T; N]);
#[derive(Clone, Copy, PartialEq)] enum E { A, B, C(u8) } #[derive(PartialEq)] enum Bar { Baz }
#[repr(C, u8)] #[allow(dead_code)] enum F { A(u8), B } #[inline(always)] fn i1() {} #[inline(never)] fn i2() {} #[inline] fn i3() {}
fn never(x: bool) -> u8 { if x { return 1 } let _y = &loop { break 5 }; loop { if x { continue } break } 2 }
fn dead() -> u8 { let x = &return 3; let _z = *x; }
fn main() {
    b(Q, 1u8); c(Q, 2u8); let _ = Bx(Q).0; 1u8.d(2); 1u8.e(2, Vecs(1)); let f: Foo = Foo { a: 1, b: (1, 2), c: PhantomData }; assert!(f.a + f.b.0 + f.b.1 == 4); let _ = f.c; let _ = K([1, 2, 3]).0;
    let e = E::A {}; assert!(e == E::A); match e { E::A {} => {} E::B { .. } => panic!(), E::C { 0: x } => assert!(x == 1) } let _ = (E::B, E::C(1)); 
    let mut n = 0; 'a: while { if n > 3 { break 'a } true } { n += 1; } while { loop { break } n < 9 } { n += 1; if n == 8 { continue } if n > 20 { break } } let mut k = 0; while (|| { loop { break } true })() { k += 1; if k > 2 { break } } assert!(n == 9 && k == 3);
    'o: loop { while { if n > 0 { break 'o } true } {} } 
    let baz = Bar::Baz; let ref C = E::C(1); assert!(*C == E::C(1)); match baz { x => assert!(x == Bar::Baz) } match (1, &E::B) { (_, y) => assert!(*y == E::B) } 
    let p = &1u32 as *const u32; unsafe { let q: *const u8 = p as *const _; let _ = q.read(); let r = p as *const _; let s: *const u32 = r; assert!(r.read() == 1 && s.read() == 1); }
    let l = loop { break; }; assert!(l == ()); let m = 'z: loop { loop { break 'z 4 } }; assert!(m == 4 && never(true) == 1 && dead() == 3); i1(); i2(); i3(); loop { if m == 4 { break } else { () } }
}
