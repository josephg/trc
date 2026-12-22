// dyn of traits with bounds on associated types in place, and from macros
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
mod d1 { use super::*; trait A: Iterator<Item: Into<u64>> { fn go(&mut self) -> usize where Self: Sized { 1 } } struct C(u8); impl Iterator for C { type Item = u8; fn next(&mut self) -> Option<u8> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } } impl A for C {} pub fn main() { let mut c = C(3); let d: &mut dyn A<Item = u8> = &mut c; let mut t = 0u64; while let Some(x) = d.next() { t += x as u64; } num(t as usize); } }
mod d3 { use super::*; macro_rules! m { ($t:ty) => { &dyn $t } } pub fn main() {} }
mod d4 { use super::*; trait A { fn f(&self) -> usize; } impl A for u8 { fn f(&self) -> usize { *self as usize } } macro_rules! m { ($($t:tt)*) => { fn g(x: &(dyn $($t)*)) -> usize { x.f() } } } m!(A + Send); pub fn main() { num(g(&5u8)); } }
mod d5 { use super::*; trait A { type T; fn f(&self) -> Self::T; } trait B: A<T: Copy> { } impl A for u8 { type T = u16; fn f(&self) -> u16 { *self as u16 } } impl B for u8 {} fn g(x: &dyn B<T = u16>) -> (u16, u16) { let y = x.f(); (y, y) } pub fn main() { num(g(&5u8).1 as usize); } }
fn main() { d1::main(); end(); d3::main(); end(); d4::main(); end(); d5::main(); end(); }
