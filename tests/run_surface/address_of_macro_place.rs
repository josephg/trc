// The address of a place that a macro gives, and of one behind a block.
use std::ptr::{addr_of, addr_of_mut};
struct Q { head: *mut u32, tail: *mut u32 }
macro_rules! DEQ { ($q:expr) => { *{ let fresh = $q.head; $q.head = $q.head.wrapping_offset(1); fresh } } }
fn main() { let mut a = [5u32, 6, 7]; let p = a.as_mut_ptr(); let mut q = Q { head: p, tail: p }; let q = &raw mut q; unsafe {
    *addr_of_mut!(DEQ!((*q))) += 10; println!("{}", *addr_of!(DEQ!((*q)))); let r = &raw mut *{ p }; *r += 1; println!("{a:?} {}", (*q).tail == p); } }
