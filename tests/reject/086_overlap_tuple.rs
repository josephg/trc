trait A {}
impl<T> A for (T, T) {}
impl<T> A for (u8, T) {}
fn main() {}
