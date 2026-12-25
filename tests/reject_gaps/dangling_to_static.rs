#[repr(C)] union U { a: &'static u8, b: &'static u32 } static B: u8 = 1; static F: &u32 = unsafe { U { a: &B }.b }; fn main() {}
