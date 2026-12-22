unsafe fn u() {} static mut M: i32 = 1; struct S(i32);  fn main() { let p = &1 as *const i32; let q = p.offset(1); }
