//@ al.rs:
// The allocator of a library counts what fns of the real library ask for, whose code is ready in the image.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::*};
pub static N: AtomicUsize = AtomicUsize::new(0);
struct C;
unsafe impl GlobalAlloc for C {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { N.fetch_add(100, Relaxed); unsafe { System.dealloc(p, l) } }
}
#[global_allocator] static A: C = C;
pub fn text(n: usize) -> String { "ab".repeat(n) }
//@ main.rs: al
use std::sync::atomic::Ordering::*;
fn main() {
    let a = al::N.load(Relaxed);
    let s = al::text(3); let t = s.clone(); let b: Box<str> = "x".into();
    let one = al::N.load(Relaxed) - a;
    drop((s, t, b));
    println!("{one} {}", al::N.load(Relaxed) - a);
}
//@ expected
3 303
