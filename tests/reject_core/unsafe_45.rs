unsafe fn u() {} static mut M: i32 = 1; struct S(i32);  fn main() { let v = std::mem::transmute::<u32, i32>(1); }
