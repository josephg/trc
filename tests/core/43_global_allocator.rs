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
use std::alloc::{GlobalAlloc, Layout, System}; use std::sync::atomic::{AtomicUsize, Ordering::*}; struct C(AtomicUsize, AtomicUsize); unsafe impl GlobalAlloc for C { unsafe fn alloc(&self, l: Layout) -> *mut u8 { self.0.fetch_add(l.size(), Relaxed); System.alloc(l) } unsafe fn dealloc(&self, p: *mut u8, l: Layout) { self.1.fetch_add(l.size(), Relaxed); System.dealloc(p, l) } } #[global_allocator] static A: C = C(AtomicUsize::new(0), AtomicUsize::new(0)); fn main() { let (a, d) = (A.0.load(Relaxed), A.1.load(Relaxed)); unsafe { let l = Layout::new::<[u8; 100]>(); let p = std::alloc::alloc(l); *p = 9; let p = std::alloc::realloc(p, l, 150); num(*p as usize); std::alloc::dealloc(p, Layout::new::<[u8; 150]>()); } num(A.0.load(Relaxed) - a); num(A.1.load(Relaxed) - d); }
