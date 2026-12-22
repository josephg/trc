static mut M: i32 = 3; const A: &i32 = unsafe { &M }; fn main() { let x = A; match &3 { A => {} _ => {} } }
