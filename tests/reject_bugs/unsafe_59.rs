unsafe fn u() {} static mut M: i32 = 1; struct S(i32); static mut A: [i32; 2] = [1, 2]; static mut Q: S = S(1);  fn main() { let p = &S(1) as *const S; let S(x) = *p; }
