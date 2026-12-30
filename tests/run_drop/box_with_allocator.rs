// A box drops its content, its memory and its allocator, also when one of them panics.
#![feature(allocator_api)]
use std::alloc::*; use std::ptr::NonNull;
struct A(&'static str); unsafe impl Allocator for A { fn allocate(&self, l: Layout) -> Result<NonNull<[u8]>, AllocError> { println!("{} takes {}", self.0, l.size()); Global.allocate(l) } unsafe fn deallocate(&self, p: NonNull<u8>, l: Layout) { println!("{} frees {}", self.0, l.size()); unsafe { Global.deallocate(p, l) } } }
impl Drop for A { fn drop(&mut self) { println!("{} gone", self.0) } }
struct D(u32); impl Drop for D { fn drop(&mut self) { println!("D{}", self.0); if self.0 == 9 { panic!("nine") } } }
fn main() {
  std::panic::set_hook(Box::new(|_| {}));
  let b = Box::new_in(D(1), A("one")); drop(b);
  let c = Box::new_in([D(2), D(3)], A("two")); let c: Box<[D], A> = c; drop(c);
  println!("{}", std::panic::catch_unwind(|| { let _c = Box::new_in((D(9), D(4)), A("three")); }).is_err());
  let d: Box<dyn std::any::Any, A> = Box::new_in(D(9), A("four")); println!("{}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(d))).is_err());
  let e = Box::new_in(D(5), A("five")); let D(_) = *e; let v = *e; println!("moved"); drop(v); println!("end");
}
