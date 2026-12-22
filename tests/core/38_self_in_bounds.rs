// A trait whose own bounds rest on Self implementing it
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
mod i1 { use super::*; trait Y<T>: Sized where T: Y<Self> { fn g(&self) {} } impl Y<u8> for u8 { } pub fn main() { 1u8.g(); } }
mod i2 { use super::*; trait Y<T: ?Sized> where T: Y<Self> { fn g(&self) {} } impl Y<u8> for u8 { } pub fn main() { 1u8.g(); } }
fn main() { i1::main(); end(); i2::main(); end(); }
