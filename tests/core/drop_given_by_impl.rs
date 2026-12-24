// Nothing here says that it has values that need drop but the methods called, which are those of impls for a plain type.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::*};
struct A;
static N: AtomicIsize = AtomicIsize::new(0);
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { N.fetch_sub(1, Relaxed); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static G: A = A;
fn work(i: u32) -> usize {
    let x = "abc".to_owned();
    let y = Some(str::to_owned("de"));
    x.len() + y.as_ref().map_or(0, |y| y.len()) + i as usize
}
fn main() {
    println!("{}", work(1));
    let a = N.load(Relaxed);
    for i in 0..10 { std::hint::black_box(work(i)); }
    println!("{}", N.load(Relaxed) - a);
}
