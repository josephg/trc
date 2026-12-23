// Nothing here names a type that needs drop. Core uses some within `sort`, whose memory must be freed; and a method may turn out to give one, though one of ours has the same name.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
struct Count(Cell<isize>, Cell<usize>);
unsafe impl Sync for Count {}
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { self.0.set(self.0.get() + 1); self.1.set(self.1.get() + 1); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { self.0.set(self.0.get() - 1); unsafe { System.dealloc(p, l) } }
}
#[global_allocator] static A: Count = Count(Cell::new(0), Cell::new(0));
struct Big([u64; 9]);
fn generic<T: Copy + PartialOrd, const N: usize>(mut a: [T; N]) -> [T; N] { a.sort_by(|x, y| if x < y { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater }); a }
fn main() {
    let (live, all) = (A.0.get(), A.1.get());
    let mut a = [0u32; 3000]; let mut s = 1u32; let mut i = 0; while i < a.len() { s = s.wrapping_mul(1103515245).wrapping_add(12345); a[i] = s >> 8; i += 1; }
    let b = generic(a); let mut i = 1; while i < b.len() { assert!(b[i - 1] <= b[i]); i += 1; }
    let mut c = [const { Big([0; 9]) }; 900]; let mut i = 0; while i < c.len() { c[i].0[3] = a[i] as u64; i += 1; }
    c.sort_by_key(|x| x.0[3]); let mut i = 1; while i < c.len() { assert!(c[i - 1].0[3] <= c[i].0[3]); i += 1; }
    assert!(A.0.get() == live && A.1.get() > all);
}
