// E0277
fn h<T: ?Sized>() -> usize { std::mem::align_of::<T>() } fn main() {}
