// What is in a box is moved out: then the memory is freed and the allocator dropped.
#![feature(allocator_api)]
use std::alloc::*; use std::ptr::NonNull;
struct A(u8);
unsafe impl Allocator for A {
    fn allocate(&self, l: Layout) -> Result<NonNull<[u8]>, AllocError> { Global.allocate(l) }
    unsafe fn deallocate(&self, p: NonNull<u8>, l: Layout) { println!("free {}", self.0); Global.deallocate(p, l); }
}
impl Drop for A { fn drop(&mut self) { println!("A {}", self.0); } }
struct H(u8); impl Drop for H { fn drop(&mut self) { println!("H {}", self.0); } }
fn main() {
    let t = std::hint::black_box(true);
    { let b = Box::new_in(H(1), A(1)); drop(*b); println!("."); }
    { let b = Box::new_in(H(2), A(2)); if t { drop(*b); } else { drop(b); } println!("."); }
    { let b = Box::new_in(H(3), A(3)); if t { drop(*b); } println!("."); }
    { let b = Box::new_in(H(4), A(4)); if !t { drop(*b); } println!("."); }
    { let b = Box::new_in(H(5), A(5)); if !t { drop(*b); } else { drop(b); } println!("."); }
    { let b = Box::new_in((H(6), H(7)), A(6)); if t { drop(b.0); } else { drop(b); } println!("."); }
    { let b = Box::new_in((H(8), H(9)), A(8)); if t { drop(b.0); } println!("."); }
    { let mut b = Box::new_in(H(10), A(10)); if t { drop(*b); *b = H(11); } println!("."); }
}
