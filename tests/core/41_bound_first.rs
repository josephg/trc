// Bounds of a called fn say what its arguments are coerced to
use std::mem::size_of_val;
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: usize) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
fn end() { pc(b' '); }
trait Len { fn len_(&self) -> usize; fn bump(&mut self) {} }
impl Len for str { fn len_(&self) -> usize { self.len() } }
impl Len for [u8] { fn len_(&self) -> usize { self.len() } fn bump(&mut self) { self[0] += 1; } }
impl Len for u8 { fn len_(&self) -> usize { *self as usize } fn bump(&mut self) { *self += 1; } }
impl<T: Len + ?Sized> Len for &T { fn len_(&self) -> usize { (**self).len_() + 100 } }
mod p1 { use super::*; trait D { type T: ?Sized; fn d(&self) -> &Self::T; } struct P<X>(X); impl<X: std::ops::Deref> std::ops::Deref for P<X> { type Target = X::Target; fn deref(&self) -> &X::Target { &*self.0 } } fn eq<A: std::ops::Deref, B: std::ops::Deref>(a: &P<A>, b: &P<B>) -> bool where A::Target: PartialEq<B::Target> { A::Target::eq(a, b) } pub fn main() { if eq(&P(&1u8), &P(&1u8)) { num(1); } if !eq(&P("a"), &P("b")) { num(2); } } }
mod p2 { use super::*; struct P<X>(X); impl<X: std::ops::Deref> std::ops::Deref for P<X> { type Target = X::Target; fn deref(&self) -> &X::Target { &*self.0 } } fn eq<T: PartialEq<U> + ?Sized, U: ?Sized, A: std::ops::Deref<Target = T>, B: std::ops::Deref<Target = U>>(a: &P<A>, b: &P<B>) -> bool { T::eq(a, b) } pub fn main() { if eq(&P(&1u8), &P(&1u8)) { num(1); } } }
mod p3 { use super::*; struct F(u8); struct W(F); impl std::ops::Deref for W { type Target = F; fn deref(&self) -> &F { &self.0 } } impl PartialEq for F { fn eq(&self, o: &F) -> bool { self.0 == o.0 } } trait C<T: ?Sized> { fn c(&self, t: &T) -> usize; } impl C<str> for F { fn c(&self, t: &str) -> usize { t.len() } } struct S(&'static str); impl std::ops::Deref for S { type Target = str; fn deref(&self) -> &str { self.0 } } pub fn main() { if F::eq(&F(1), &W(F(1))) { num(1); } num(F(1).c(&S("abc"))); num(C::c(&F(1), &S("ab"))); } }
mod p4 { use super::*; fn f<T: Into<u64> + Copy>(t: T) -> u64 { let x: u64 = t.into(); x + T::into(t) } pub fn main() { num(f(3u8) as usize); let y: u32 = 7u8.into(); num(y as usize); num(u64::from(5u16) as usize); let z = i64::from(4u8); num(z as usize); } }
fn main() { p1::main(); end(); p2::main(); end(); p3::main(); end(); p4::main(); end(); }
