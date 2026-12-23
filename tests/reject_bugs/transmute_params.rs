fn f<T, U>(t: T) -> U { unsafe { std::mem::transmute::<T, U>(t) } } fn main() {}
