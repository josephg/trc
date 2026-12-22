static mut X: i32 = 3; const C: i32 = unsafe { X }; fn main() { C; }
