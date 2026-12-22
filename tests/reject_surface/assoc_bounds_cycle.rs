trait A { type T; }
trait B: A<T: B> {}
fn main() {}
