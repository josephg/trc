fn f<T>(t: T) -> u32 { unsafe { core::mem::transmute(t) } } fn main() { f(1u64); }
