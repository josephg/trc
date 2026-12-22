unsafe fn u() {} static mut M: i32 = 1; struct S(i32); static mut A: [i32; 2] = [1, 2]; static mut Q: S = S(1); struct D; impl Drop for D { fn drop(&mut self) { u(); } } fn main() { let q = D; }
