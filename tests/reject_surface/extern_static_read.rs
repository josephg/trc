extern "C" { static X: i32; } const C: i32 = unsafe { X }; fn main() {}
