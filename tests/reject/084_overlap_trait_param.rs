trait A<X> {}
impl<X> A<X> for u8 {}
impl A<u8> for u8 {}
fn main() {}
