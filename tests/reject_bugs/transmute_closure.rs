fn main() { let c = || { let x: u32 = unsafe { std::mem::transmute(1u64) }; x }; }
