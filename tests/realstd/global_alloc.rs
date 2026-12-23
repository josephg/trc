use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Al; static N: AtomicUsize = AtomicUsize::new(0); static LIVE: AtomicUsize = AtomicUsize::new(0);
extern "C" { fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); }
unsafe impl GlobalAlloc for Al {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); LIVE.fetch_add(l.size(), Relaxed); malloc(l.size()) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Relaxed); free(p) }
}
#[global_allocator] static A: Al = Al;
fn main() {
    let v: Vec<i32> = Vec::with_capacity(8); println!("{} {}", N.load(Relaxed), LIVE.load(Relaxed));
    drop(v); println!("{}", LIVE.load(Relaxed));
    let mut s = String::new(); for i in 0..100 { s.push('x'); } println!("{} {}", s.len(), LIVE.load(Relaxed));
    let b = Box::new([1u64; 4]); println!("{} {}", b[3], LIVE.load(Relaxed)); drop((b, s)); println!("{}", LIVE.load(Relaxed));
}
