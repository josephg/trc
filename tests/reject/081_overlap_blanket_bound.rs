trait A {}
trait B {}
impl B for u8 {}
impl<T: B> A for T {}
impl A for u8 {}
fn main() {}
