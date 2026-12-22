// Self as an argument for a parameter with ?Sized in the bounds of a trait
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
mod h1 { use super::*; trait Y<'a, T: ?Sized> where T: Y<'a, Self> { type V: ?Sized; } impl<'a> Y<'a, u8> for u8 { type V = str; } pub fn main() {} }
mod h2 { use super::*; trait Y<T: ?Sized> where T: Y<Self> { fn g(&self) {} } impl Y<u8> for u8 { } impl Y<str> for str {} pub fn main() { 1u8.g(); } }
mod h3 { use super::*; trait Y<T: ?Sized>: Z<Self> { fn g(&self) {} } trait Z<T: ?Sized> { } impl Z<u8> for u8 { } impl Y<u8> for u8 {} pub fn main() { 1u8.g(); } }
mod k5 { use super::*; struct F(<&'static [u8] as std::ops::Deref>::Target); pub fn main() { let x: &F; std::mem::size_of::<&F>(); num(std::mem::size_of::<&F>()); } }
fn main() { h1::main(); end(); h2::main(); end(); h3::main(); end(); k5::main(); end(); }
