fn f<T>(t: T) { unsafe { std::mem::transmute::<u64, u32>(1u64) }; } fn main() {}
