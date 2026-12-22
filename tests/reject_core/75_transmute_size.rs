fn main() { let x: u64 = unsafe { core::mem::transmute(1u32) }; }
