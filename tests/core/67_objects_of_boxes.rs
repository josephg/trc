// A tuple or an array for a box of `dyn`; objects that are boxes themselves are dropped.
static mut L: [u8; 16] = [0; 16]; static mut K: usize = 0;
struct D(u8); impl Drop for D { fn drop(&mut self) { unsafe { L[K] = self.0; K += 1; } } }
trait M { fn m(&self) -> u8 { 1 } } impl M for Box<D> {} impl M for (D, D) {} impl M for Box<Box<D>> {} impl M for D {} impl M for Box<dyn M> {} impl M for [D; 2] {} impl M for u8 {} impl M for Box<u8> {}
fn seen(l: &[u8]) { unsafe { assert!(K == l.len()); let mut i = 0; while i < K { assert!(L[i] == l[i]); i += 1; } K = 0; } }
fn main() {
    { let a: Box<dyn M> = Box::new(Box::new(D(1))); assert!(a.m() == 1); } seen(&[1]);
    { let _a: Box<dyn M> = Box::new((D(1), D(2))); } seen(&[1, 2]);
    { let _a: Box<dyn M> = Box::new([D(1), D(2)]); } seen(&[1, 2]);
    { let _a: Box<dyn M> = Box::new(Box::new(Box::new(D(3)))); } seen(&[3]);
    { let i: Box<dyn M> = Box::new(D(4)); let _a: Box<dyn M> = Box::new(i); } seen(&[4]);
    { let _a: Box<dyn M> = Box::new(Box::new(5u8)); } seen(&[]);
}
