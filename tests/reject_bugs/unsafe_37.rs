unsafe fn u() {} static mut M: i32 = 1; struct S(i32);  fn main() { unsafe { fn g() { u(); } g() } }
