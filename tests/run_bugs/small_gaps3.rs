// Closures that return closures, `where` before `=`, comparisons with coercions, fields behind Deref, variants before fns of the same name.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
mod t0 { use super::*;
pub fn main() { let f = |_: ()||x: i32, y: i32| x + y; println!("", f(())(1, 2)); let g = || || 3; println!("", g()()); let h = move |_a: i32| move || 4; println!("", h(1)()); }
}
mod t1 { use super::*;
trait T { type A where u32: Copy; type B where u32: Copy, i32: Copy; type C; type D; }
impl T for u32 { type A where u32: Copy = (); type B where u32: Copy = () where i32: Copy; type C where = (); type D where = () where; }
type L0 where u32: Copy = i32; type L1 where = ();
pub fn main() { let a: L0 = 3; let b: L1 = (); println!("", a); }
}
mod t2 { use super::*;
pub fn main() { let x = 123; let mut y = 4; let c = &raw const x; let r = &x; assert!(c == r); let m = &raw mut y; let n: *const i32 = &y; println!("", n == m); }
}
mod t3 { use super::*;
struct NotF; impl PartialEq<f64> for NotF { fn eq(&self, o: &f64) -> bool { o.is_nan() } } impl PartialEq<NotF> for f64 { fn eq(&self, o: &NotF) -> bool { o == self } }
pub fn main() { println!("", NotF == f64::NAN, 1.0 == NotF); }
}
mod t4 { use super::*;
struct S<T, F: FnOnce() -> T = fn() -> T> { f: F, x: Option<T> }
impl<T, F: FnOnce() -> T> S<T, F> { const fn new(f: F) -> Self { Self { f, x: None } } }
#[derive(Default, Debug)] struct Foo;
static L: S<Foo> = S::new(Default::default);
pub fn main() { println!("", L.x.is_none()); }
}
mod t5 { use super::*;
macro_rules! m { ($p: path) => { let _ = $p(0); let _: $p; } } struct Foo<T> { _a: T } struct S<T>(T);
pub fn main() { let g: Foo::<i32> = Foo { _a: 42 }; let f = Some(g).map(|a| a as Foo::<i32>); m!(S::<u8>); println!("", f.unwrap()._a); println!("", S(1).0); }
}
mod t6 { use super::*;
trait P: Copy {} trait C: P {} impl<T: C> P for T {} impl C for i32 {} #[derive(Clone, Copy)] struct S; impl C for S {}
#[repr(u8)] enum K { A() = 3, B = 4 } #[repr(u8)] enum L { A(), B {}, C }
pub fn main() { assert!(L::A() as u8 == 0 && L::C as i32 == 2); }
}
mod t7 { use super::*;
fn ap<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) }
fn mk<G: Fn(i32) -> H, H: Fn(i32) -> i32>(g: G, x: i32) -> i32 { g(x)(x + 1) }
struct A(i32); struct C(i32);
impl PartialEq<C> for A { fn eq(&self, o: &C) -> bool { self.0 == o.0 } }
impl PartialEq<A> for i32 { fn eq(&self, o: &A) -> bool { *self == o.0 } }
impl PartialOrd<A> for i32 { fn partial_cmp(&self, o: &A) -> Option<std::cmp::Ordering> { self.partial_cmp(&o.0) } }
struct Pair<T, U>(T, U);
fn pr<T, U>(a: T, b: U) -> Pair<T, U> { Pair(a, b) }
fn three() -> i32 { 3 }
fn four() -> i32 { 4 }
macro_rules! e { ($e:expr) => { $e } }
pub fn main() {
    println!("", mk(|_a: i32||b: i32| 7 + b, 5), mk(|_a||b| 7 + b, 5), e!(|_: i32||x: i32| x)(1)(9), (|_: &i32||x: i32| x)(&1)(8));
    let t = |_||_||x| x; println!("", t(1u8)(2i8)(3i32));
    println!("", A(3) == C(3), A(3) == C(4), A(3) != C(4), 3 == A(3), 3 != A(3), 2 < A(3), 2i32 >= A(3));
    let mut p: Pair<fn() -> i32, u8> = pr(three, 1); println!("", (p.0)()); p.0 = four; println!("", (p.0)());
    let mut o: Option<fn() -> i32> = Some::<_>(|| 5); println!("", o.unwrap()()); o = Some(three); println!("", o.unwrap()());
    let x = 5; let a = &raw const x; let mut z = 1; let b = &raw mut z; println!("", a == &x, a != b, b == &mut z, a < b || a >= b);
}
}
mod t8 { use super::*;
mod foo {
    pub struct S2 { pub(crate) x: i32, pub y: (i32, i32) } impl S2 { pub(crate) fn f(&self) -> i32 { 1 } pub fn g(&self) -> i32 { 5 } }
    pub struct S { pub(self) x: bool, y: u8, pub i: S2, z: i32 } impl S { fn f(&self) -> bool { true } fn g(&self) {} pub fn new() -> S { S { x: false, y: 1, i: S2 { x: 7, y: (2, 3) }, z: 1 } } pub fn own(&self) -> i32 { (self.x as i32) + self.f() as i32 } }
    impl std::ops::Deref for S { type Target = S2; fn deref(&self) -> &S2 { &self.i } } impl std::ops::DerefMut for S { fn deref_mut(&mut self) -> &mut S2 { &mut self.i } }
    pub struct T(bool, pub u8); pub struct U(pub i32, T); impl std::ops::Deref for T { type Target = U; fn deref(&self) -> &U { unsafe { &W } } } static W: U = U(9, T(true, 3)); pub fn t() -> T { T(false, 8) }
}
trait Tr { fn f(&self) -> i64; } impl Tr for i8 { fn f(&self) -> i64 { 4 } }
pub fn main() {
    let mut s = foo::S::new(); println!("", s.x, s.y.1, s.f(), s.g(), s.own());
    s.x = 4; s.y.0 += 5; println!("", s.x, s.y.0, s.i.x); let r = &mut s; r.x += 1; println!("", r.x);
    println!("", foo::t().0, foo::t().1);
}
}
mod t9 { use super::*;
#[derive(PartialEq)] struct Foo { x: isize }
fn foo(f: Foo) -> i32 { match () { () if let Foo { x: 0.. } = Foo { x: 42 } => 2, _ => 3 } }
pub fn main() {}
}
mod t10 { use super::*;
fn f(_: i32) {} pub fn main() { let a: fn(i32) = f; println!("", (a == f) as i32, (a != f) as i32); }
}
mod t11 { use super::*;
struct Item; trait T { type Item<'a>; } fn f<X: for<'a> T<Item<'a> = u8>>(_: X) {} pub fn main() {}
}
mod t12 { use super::*;
struct F<'a>(&'a u8); mod m { pub struct F(u8); pub fn g<'a>(_: super::F<'a>, _: super::F<'a>, _: F) {} } struct G<'a, T>(&'a T, F<'a>); impl<'a> G<'a, F<'a>> { fn x<'b>(self, _: G<'b, G<'a, F<'b>>>) {} } pub fn main() {}
}
fn main() { t0::main(); t1::main(); t2::main(); t3::main(); t4::main(); t5::main(); t6::main(); t7::main(); t8::main(); t9::main(); t10::main(); t11::main(); t12::main(); }
