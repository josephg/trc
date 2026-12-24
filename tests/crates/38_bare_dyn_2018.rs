// Until 2018 the name of a trait is the type of its objects.
//@ a.rs: io ; --edition 2018
pub mod m { pub trait A { fn b(&self) -> i64; } impl A for i64 { fn b(&self) -> i64 { *self } } }
use m::A; pub type X = A; pub struct S<'a> { pub a: &'a A, pub b: &'a mut (A + 'a) } pub struct W<T: ?Sized>(core::marker::PhantomData<T>);
impl A { pub fn c(&self) -> i64 { self.b() + 1 } } pub trait T { fn t(&self) -> i64; } impl T for A + Send { fn t(&self) -> i64 { self.b() + 2 } }
pub fn f(g: &Fn(i64) -> i64) -> i64 { g(1) } pub trait N { fn m(&self) -> i64 { 3 } } impl N { pub fn new() -> i64 { 8 } pub fn k(&self) -> i64 { self.m() + 1 } } impl N for i64 {} pub fn r(g: &for<'a> Fn(&'a i64) -> &'a i64) -> i64 { *g(&7) }
pub fn it(x: &mut Iterator<Item = i64>) -> i64 { x.next().unwrap() } #[macro_export] macro_rules! obj { ($($t:path),*) => { [$(size_of::<Option<&$t>>()),*] } }
pub fn all() -> i64 { let w: W<A>; let v: W<A + Send + 'static>; let x: &m::A = &3; let p = &1i64 as *const i64 as *const A; A::b(x) + <A>::b(x) * 10 + <A as A>::b(x) * 100 + (obj!(m::A, T, Send)[2] / size_of::<usize>()) as i64 * 1000 }
//@ main.rs: a io ; --edition 2018
extern crate a; use a::m::A;
fn main() { let mut q = 5; let s = a::S { a: &2, b: &mut q }; io::n(s.a.b() * 10 + s.b.b()); let x: &a::X = &4; io::n(x.c()); let y: &(A + Send) = &4; io::n(a::T::t(y)); io::n(a::f(&|x| x + 1)); io::n(a::r(&|x| x)); io::n(a::it(&mut (6..9))); io::n(a::all()); io::n(a::N::new()); io::n(a::N::k(&5)); }
//@ expected
25
5
6
2
7
6
2333
8
4
