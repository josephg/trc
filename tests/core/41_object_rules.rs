// Which traits have objects, names of methods and upcasts of objects, structs that end in one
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
mod b1 { use super::*; trait M {} trait X { fn foo(&self) -> usize where Self: Send { 4 } fn b(&self) -> usize where Self: Sized + M { 1 } } impl X for u8 {} pub fn main() { let x: &(dyn X + Send) = &1u8; num(x.foo()); } }
mod b2 { use super::*; trait T<A> { fn f<'a>(&'a self, a: A) -> A where A: Copy + 'a { a } type Q where Self: Sized; } impl T<u8> for u8 { type Q = u8; } pub fn main() { let x: &dyn T<u8> = &1u8; num(x.f(6) as usize); } }
mod b3 { use super::*; trait B<T> { fn b(&self, t: T) -> T { t } } trait F: B<u8> + B<u16> {} impl B<u8> for u8 {} impl B<u16> for u8 {} impl F for u8 {} pub fn main() { let x: &dyn F = &1u8; let y: &dyn B<u16> = x; num(y.b(300) as usize); } }
mod b4 { use super::*; trait T { fn f(&self) -> usize; fn g(&self) -> usize { 2 } } impl dyn T { fn h(&self) -> usize { self.f() } fn f(self: &mut Self) -> usize { 7 } } impl T for u8 { fn f(&self) -> usize { 1 } } pub fn main() { let x: &dyn T = &1u8; num(x.h()); num(x.f()); num(<dyn T as T>::f(x)); } }
mod a0 { use super::*; struct P(str); struct Q { a: u8, b: P } trait A { fn a(&self) -> usize; } struct D(u8, dyn A); struct Z<T: ?Sized>(u8, T); impl A for u8 { fn a(&self) -> usize { 6 } } pub fn main() { let p = "abc" as *const str as *const P; let q = p as *const Q; let r = q as *const [u8]; unsafe { num((&*r).len()); } let z: &Z<dyn A> = &Z(1, 2u8); let d = z as *const Z<dyn A> as *const D; unsafe { num((&*d).1.a()); } num(p as *const u8 as usize & 0); } }
mod d1 { use super::*; trait A { fn a(&self) -> usize; } struct D(u8, dyn A); struct Z<T: ?Sized>(u8, T); impl A for u64 { fn a(&self) -> usize { *self as usize } } pub fn main() { let z: &Z<dyn A> = &Z(1, 9u64); let d = unsafe { &*(z as *const Z<dyn A> as *const D) }; num(size_of::<&D>() / size_of::<usize>()); num(size_of_val(d)); num(align_of_val(d)); num(d.1.a()); num(d.0 as usize); } }
mod d2 { use super::*; trait A { fn a(&self) -> usize; } struct D { x: u16, y: dyn A } struct E(D); impl D { fn s(&self) -> usize { self.y.a() + self.x as usize } } fn f(e: &E) -> usize { e.0.s() } pub fn main() { let x: Option<&E> = None; num(size_of_val(&x) / size_of::<usize>()); num(x.map_or(3, f)); } }
fn main() { b1::main(); end(); b2::main(); end(); b3::main(); end(); b4::main(); end(); a0::main(); end(); d1::main(); end(); d2::main(); end(); }
