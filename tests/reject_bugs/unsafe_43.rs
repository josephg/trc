unsafe fn u() {} static mut M: i32 = 1; struct S(i32); fn main() { let mut a = [1]; let p = &mut a as *mut [i32; 1]; (*p)[0] = 1; }
