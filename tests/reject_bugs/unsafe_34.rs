unsafe fn u() {} static mut M: i32 = 1; struct S(i32); fn main() { let x = unsafe { 1 }; let y = [0; 2]; *(&y as *const [i32; 2] as *const i32); }
