// `Box<T>` and `Pin<T>` are as local as `T`, for impls of traits of other crates.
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
mod k2 { use super::*; trait Sugar {} trait Sweet {} impl<T: Sugar> Sweet for T {} struct L; impl Sweet for Box<L> {} pub fn main() {} }
mod k3 { use super::*; struct L; impl std::ops::Neg for Box<L> { type Output = i32; fn neg(self) -> i32 { 3 } } impl From<Box<L>> for i32 { fn from(_: Box<L>) -> i32 { 7 } } impl From<L> for std::pin::Pin<Box<L>> { fn from(l: L) -> Self { Box::pin(l) } } pub fn main() { num(-Box::new(L) as usize); num(i32::from(Box::new(L)) as usize); } }
mod k7 { use super::*; trait A {} trait B {} impl<T: A> B for T {} impl<T> B for Option<T> {} impl<T: Sized + 'static> A for Vec2<T> {} struct Vec2<T>(T); pub fn main() {} }
fn main() { k2::main(); end(); k3::main(); end(); k7::main(); end(); }
