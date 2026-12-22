trait A {}
impl<T: Copy> A for &T {}
impl A for &u8 {}
fn main() {}
