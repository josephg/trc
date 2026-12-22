trait N {}
impl N for u8 {}
trait K {}
impl<T: N> K for T {}
impl<T> K for &mut T {}
fn main() {}
