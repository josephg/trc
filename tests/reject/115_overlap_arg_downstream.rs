trait N<X> {}
trait K<X> {}
impl<T: N<X>, X> K<X> for T {}
impl<X> K<X> for bool {}
fn main() {}
