fn g<T>(t: T) -> impl Sized { t } fn main() { let mut a = g(1u8); a = g(1i32); }
