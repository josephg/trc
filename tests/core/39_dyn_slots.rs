// A slot of a vtable has the signature that the trait gives it, whatever the impl asks for and however late the types are known.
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
mod p1 { use super::*; trait A { fn f<'a>(&self, x: &'a u8) -> &'a u8 where Self: Sized { x } fn g(&self, x: &'static usize) -> usize; } struct S; impl A for S { fn g(&self, x: &usize) -> usize { *x + 1 } } static K: usize = 4; pub fn main() { let a: &dyn A = &S; num(a.g(&K)); } }
mod p2 { use super::*; trait A<T> { fn f(&self, t: T) -> T where T: Copy; } struct S; impl<T> A<T> for S { fn f(&self, t: T) -> T { t } } pub fn main() { let a: &dyn A<u8> = &S; num(a.f(3) as usize); let b: &dyn A<(usize, usize, usize)> = &S; num(b.f((1, 2, 3)).2); let c: &dyn A<f64> = &S; num(c.f(2.5) as usize); } }
mod p3 { use super::*; trait A { type O; fn f(&self) -> Self::O; fn g(&self, o: Self::O) -> usize; } struct S<T>(T); impl<T: Copy> A for S<T> { type O = T; fn f(&self) -> T { self.0 } fn g(&self, _: T) -> usize { size_of::<T>() } } pub fn main() { let a: &dyn A<O = f32> = &S(1.5); num((a.f() * 2.0) as usize); num(a.g(1.0)); let b: &dyn A<O = [usize; 3]> = &S([1, 2, 3]); num(b.f()[1]); num(b.g([0; 3])); let c: &dyn A<O = &'static str> = &S("abc"); num(c.f().len()); num(c.g("")); let d: &dyn A<O = ()> = &S(()); d.f(); num(d.g(())); } }
mod p4 { use super::*; trait A { fn f(&self, t: &dyn Fn(usize) -> usize) -> usize where Self: 'static; } impl<T: Copy + Into<usize>> A for T { fn f(&self, t: &dyn Fn(usize) -> usize) -> usize { t((*self).into()) } } pub fn main() { let a: &dyn A = &7u8; num(a.f(&|x| x + 1)); let b: &dyn A = &9usize; num(b.f(&|x| x * 2)); } }
fn main() { p1::main(); end(); p2::main(); end(); p3::main(); end(); p4::main(); end(); }
