fn main() { if false { unsafe { std::mem::transmute::<u64, u32>(1u64) }; } }
