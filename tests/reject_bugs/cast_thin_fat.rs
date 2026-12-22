fn main() { let a = [1u8]; let p = &a[0] as *const u8 as *const [u8]; }
