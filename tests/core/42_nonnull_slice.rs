use std::ptr::NonNull;
fn main() { let mut a = [1u8, 2, 3]; let p: NonNull<[u8]> = NonNull::from(&mut a); assert!(p.len() == 3 && !p.is_empty()); let q = NonNull::slice_from_raw_parts(NonNull::from(&mut a[0]), 2); assert!(unsafe { q.as_ref() }[1] == 2 && q.len() == 2); }
