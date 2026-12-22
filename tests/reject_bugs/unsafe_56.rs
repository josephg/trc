unsafe fn u() {} static mut M: i32 = 1; struct S(i32); static mut A: [i32; 2] = [1, 2]; static mut Q: S = S(1); fn v() {} fn main() { let mut f: fn() = v; f = u; }
