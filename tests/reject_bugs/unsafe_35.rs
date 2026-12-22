unsafe fn u() {} static mut M: i32 = 1; struct S(i32); fn main() { let s = S(1); let p = &s as *const S; let r = &(*p).0; }
