// `::core::pin::pin!(x)`: what a macro named by such a path keeps lives as long as the variable.
use std::pin::Pin;
struct R(u32); impl Drop for R { fn drop(&mut self) { println!("drop {}", self.0); } }
macro_rules! each { ($($x:ident),* $(,)?) => { $( let mut $x = ::core::pin::pin!($x); )* } }
macro_rules! one { ($x:ident) => { let mut $x = ::core::pin::pin!($x); } }
macro_rules! two { ($x:ident) => { let mut $x = std::pin::pin!($x); let _y = 1; } }
macro_rules! same { ($x:expr) => { ::core::pin::pin!($x) } }
fn a() { let r = R(1); each!(r); println!("in {}", r.as_mut().0); }
fn b() { let r = R(2); one!(r); println!("in {}", r.as_mut().0); }
fn c() { let r = R(3); two!(r); println!("in {}", r.as_mut().0); }
fn d() { let r = R(4); let mut r = same!(r); println!("in {}", r.as_mut().0); }
fn e() { let r = R(5); { each!(r); println!("in {}", r.as_mut().0); } println!("e"); }
fn f() { let (r, q) = (R(6), R(7)); each!(r, q); println!("in {} {}", r.as_mut().0, q.0); }
fn g() { let r = R(8); let mut r: Pin<&mut R> = ::core::pin::pin!(r); println!("in {}", r.as_mut().0); }
macro_rules! tmp { ($x:ident) => { let $x = &R(9); } } macro_rules! tmp2 { ($($x:ident)*) => { $(let $x = &mut { R(10) };)* } }
fn h() { tmp!(x); tmp2!(y); println!("in {} {}", x.0, y.0); }
fn main() { a(); b(); c(); d(); e(); f(); g(); h(); }
