unsafe fn u() {} static mut M: i32 = 1; struct S(i32); static mut A: [i32; 2] = [1, 2]; static mut Q: S = S(1);  fn main() { let f = (u, 1); f.0(); }
