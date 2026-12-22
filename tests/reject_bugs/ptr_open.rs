fn main() { let p = &1u32 as *const u32; unsafe { let b = p as *const _; let _b: u8 = b.read(); } }
