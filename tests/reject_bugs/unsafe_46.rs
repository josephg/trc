unsafe fn u() {} static mut M: i32 = 1; struct S(i32); fn main() { let p: *mut i32 = &raw mut M; p.write(1); }
