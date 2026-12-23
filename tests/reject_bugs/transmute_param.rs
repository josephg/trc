fn f<T>(t: T) { unsafe { std::mem::transmute::<T, u32>(t) }; } fn main() {}
