// The program never says `Box`: it gets boxes from the types, fns, aliases and macros of a library, and through a library that does not say it either.
//@ la.rs:
extern "C" { fn putchar(c: i32) -> i32; }
pub fn pc(c: u8) { unsafe { putchar(c as i32); } }
pub fn num(n: usize) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
pub struct D(pub usize);
impl Drop for D { fn drop(&mut self) { num(self.0); } }
pub struct H { pub b: Box<(D, D)>, pub c: D }
pub fn mk(n: usize) -> H { H { b: Box::new((D(n), D(n + 1))), c: D(n + 2) } }
pub type Al = Box<D>;
pub fn al(n: usize) -> Al { Box::new(D(n)) }
pub fn hidden(n: usize) -> impl Fn() -> usize { let b = Box::new(n); move || *b }
#[macro_export] macro_rules! bx { ($e:expr) => { $crate::boxit($e) } }
#[macro_export] macro_rules! by { ($e:expr) => { ::std::boxed::Box::new($e) } }
pub fn boxit<T>(t: T) -> Box<T> { Box::new(t) }
pub struct G<T>(pub Box<T>, pub Box<T>);
pub fn g<T>(a: T, b: T) -> G<T> { G(Box::new(a), Box::new(b)) }
//@ lb.rs:
extern "C" { fn putchar(c: i32) -> i32; }
pub fn pc(c: u8) { unsafe { putchar(c as i32); } }
pub fn num(n: usize) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
pub struct D(pub usize);
pub struct H { pub b: Box<(D, D)>, pub c: D }
pub fn mk(n: usize) -> H { H { b: Box::new((D(n), D(n + 1))), c: D(n + 2) } }
pub type Al = Box<D>;
pub fn al(n: usize) -> Al { Box::new(D(n)) }
pub fn hidden(n: usize) -> impl Fn() -> usize { let b = Box::new(n); move || *b }
#[macro_export] macro_rules! bx { ($e:expr) => { $crate::boxit($e) } }
#[macro_export] macro_rules! by { ($e:expr) => { ::std::boxed::Box::new($e) } }
pub fn boxit<T>(t: T) -> Box<T> { Box::new(t) }
pub struct G<T>(pub Box<T>, pub Box<T>);
pub fn g<T>(a: T, b: T) -> G<T> { G(Box::new(a), Box::new(b)) }
//@ lc.rs: la
pub use la::*;
pub struct W { pub h: H, pub n: usize }
pub fn w(n: usize) -> W { W { h: mk(n), n } }
//@ main.rs: la lb lc
macro_rules! all { ($m:ident $l:ident) => { mod $m { use $l::*;
pub fn go() {
  { let h = mk(1); pc(b'a'); } pc(b'\n');
  { let h = mk(1); let c = h.c; pc(b'a'); } pc(b'\n');
  { let h = mk(1); let b = h.b; pc(b'a'); } pc(b'\n');
  { let h = mk(1); let x = h.b.1; pc(b'a'); drop(x); pc(b'b'); } pc(b'\n');
  { let h = mk(1); let t = *h.b; pc(b'a'); } pc(b'\n');
  { let mut h = mk(1); h.b = mk(5).b; pc(b'a'); h.b.0 = D(8); pc(b'b'); } pc(b'\n');
  { let a: Al = al(3); let d = *a; pc(b'a'); } pc(b'\n');
  { let f = hidden(4); num(f()); } pc(b'\n');
  { let b = bx!(D(6)); pc(b'a'); let d = *b; pc(b'b'); } pc(b'\n');
  { let b = by!(D(6)); pc(b'a'); let d = *b; pc(b'b'); } pc(b'\n');
  { let x = g(D(1), D(2)); let y = *x.1; pc(b'a'); } pc(b'\n');
  { let x = mk(1); let f = move || { let z = x.b.0; pc(b'f'); }; f(); pc(b'a'); } pc(b'\n');
  { let mut k = 0; while k < 200000 { let a = boxit([k; 1000]); k += a[7] - k + 1; } } // more than there is, if it is not freed
} } } }
all!(a la); all!(b lb); all!(c lc);
fn main() { a::go(); b::go(); c::go(); let w = lc::w(1); let x = w.h.c; lc::pc(b'e'); }
//@ expected
a123
a312
a123
a2b13
a123
127a5b863
a3
4
ab6
ab6
a21
f12a3
a
a
a
ab
a
ab
a
4
ab
ab
a
fa
a123
a312
a123
a2b13
a123
127a5b863
a3
4
ab6
ab6
a21
f12a3
e312