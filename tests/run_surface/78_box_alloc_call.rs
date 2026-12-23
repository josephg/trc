// Boxes with an allocator of their own that are called: by value, with a tuple of arguments through `FnOnce`, and as objects. What is eaten frees its memory with its allocator.
#![feature(allocator_api)]
use std::alloc::{AllocError, Allocator, Global, Layout}; use std::cell::Cell; use std::ptr::NonNull;
#[derive(Clone, Copy)] struct Count<'a>(&'a Cell<i32>, &'a Cell<i32>);
unsafe impl Allocator for Count<'_> {
    fn allocate(&self, l: Layout) -> Result<NonNull<[u8]>, AllocError> { self.0.set(self.0.get() + 1); Global.allocate(l) }
    unsafe fn deallocate(&self, p: NonNull<u8>, l: Layout) { self.1.set(self.1.get() + 1); Global.deallocate(p, l) }
}
struct D<'a>(&'a Cell<i32>); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1); } }
fn once<F: FnOnce(u32, u64) -> u64>(f: F) -> u64 { f(3, 4) }
fn main() {
    let (a, b, d) = (Cell::new(0), Cell::new(0), Cell::new(0)); let c = Count(&a, &b);
    let x = D(&d); let f = Box::new_in(move |p: u32, q: u64| { let _y = &x; p as u64 * q }, c); assert!(f(3, 4) == 12); drop(f); assert!((a.get(), b.get(), d.get()) == (1, 1, 1));
    let x = D(&d); let f = Box::new_in(move |p: u32, q: u64| { let _y = x; p as u64 + q }, c); assert!(once(f) == 7 && (a.get(), b.get(), d.get()) == (2, 2, 2));
    let x = D(&d); let f: Box<dyn FnOnce(u32, u64) -> u64 + '_, Count> = Box::new_in(move |p: u32, q: u64| { let _y = x; q - p as u64 }, c); assert!(once(f) == 1 && (a.get(), b.get(), d.get()) == (3, 3, 3));
    let x = D(&d); let f: Box<dyn FnOnce(u32, u64) -> u64 + '_, Count> = Box::new_in(move |p: u32, q: u64| { let _y = x; q - p as u64 }, c); drop(f); assert!((a.get(), b.get(), d.get()) == (4, 4, 4));
}
