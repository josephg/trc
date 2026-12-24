trait T {}
trait U {}
impl<X: U> T for X {}
impl<X: T> U for X {}
fn f<X: T>() {}
fn main() { f::<u8>(); }
