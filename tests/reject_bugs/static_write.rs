static A: i32 = { let r = unsafe { &mut *(&B as *const i32 as *mut i32) }; *r = 1; 2 }; static B: i32 = 1; fn main() {}
