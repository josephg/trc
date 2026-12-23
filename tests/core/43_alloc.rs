// Layout, the allocator of the system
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
mod a1 { use super::*; use std::alloc::{alloc, dealloc, realloc, alloc_zeroed, Layout}; pub fn main() { unsafe { let l = Layout::new::<u64>(); let p = alloc(l) as *mut u64; *p = 7; num(*p as usize); let q = realloc(p as *mut u8, l, 80) as *mut u64; num(*q as usize); *q.add(9) = 3; num(*q.add(9) as usize); dealloc(q as *mut u8, Layout::from_size_align(80, 8).unwrap()); let l = Layout::from_size_align(256, 128).unwrap(); let p = alloc_zeroed(l); num(p as usize % 128); num(*p.add(255) as usize); dealloc(p, l); } } }
mod a2 { use super::*; use std::alloc::Layout; pub fn main() { let l = Layout::array::<u32>(5).unwrap(); num(l.size()); num(l.align()); let (m, o) = Layout::new::<u8>().extend(l).unwrap(); num(m.size()); num(o); num(m.pad_to_align().size()); num(Layout::from_size_align(8, 3).is_err() as usize); num(Layout::array::<u64>(usize::MAX / 8).is_err() as usize); num(Layout::for_value("abc").size()); num(Layout::for_value(&[1u16, 2][..]).align()); if l == Layout::from_size_align(20, 4).unwrap() { num(1); } num(size_of::<Option<Layout>>() / size_of::<usize>()); } }
fn main() { a1::main(); end(); a2::main(); end(); }
