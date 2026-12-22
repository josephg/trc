static mut A: &mut i32 = &mut 5; fn main() { unsafe { *A = 6; assert!(*A == 6); } }
