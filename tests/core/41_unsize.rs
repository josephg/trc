// The traits Unsize and CoerceUnsized; by-value self in an object
#![feature(unsize, coerce_unsized)]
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
mod u1 { use super::*; use std::marker::Unsize; use std::ops::CoerceUnsized; struct S<T: ?Sized>(*const T); impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<S<U>> for S<T> {} pub fn main() { let x = [1u8, 2]; let s: S<[u8]> = S(&x as *const [u8; 2]); num(unsafe { &*s.0 }.len()); } }
mod u5 { use super::*; use std::ops::CoerceUnsized; fn g<P: CoerceUnsized<Q>, Q>(p: P) {} pub fn main() { g::<&[u8; 2], &[u8]>(&[1, 2]); num(1); } }
mod u6 { use super::*; use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} trait A {} impl A for u8 {} struct F<T: ?Sized>(T); pub fn main() { g::<[u8; 2], [u8]>(); g::<u8, dyn A>(); g::<F<u8>, F<dyn A>>(); num(1); } }
mod u8 { use super::*; use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} trait A {} trait B: A {} pub fn main() { g::<dyn B, dyn A>(); g::<dyn B + Send, dyn B>(); num(1); } }
mod w1 { use super::*; trait A { fn f(self) -> usize; fn g(&self) -> usize { 4 } } impl A for u8 { fn f(self) -> usize { self as usize } } pub fn main() { let d: &dyn A = &3u8; num(d.g()); num(3u8.f()); } }
mod w3 { use super::*; trait A { fn f(self) -> usize where Self: Sized { 5 } fn g(&self) -> usize { 4 } } impl A for u8 {} pub fn main() { let d: &dyn A = &3u8; num(d.g()); num(3u8.f()); } }
fn main() { u1::main(); end(); u5::main(); end(); u6::main(); end(); u8::main(); end(); w1::main(); end(); w3::main(); end(); }
