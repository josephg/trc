fn main() { let _a: &mut u8 = unsafe { std::mem::transmute(&1u8) }; }
