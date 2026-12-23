// E0038
// The type of what an `async fn` gives, written out: `async fn` is not there yet.
trait A { fn f(&self) -> impl Sized; } fn g(a: &dyn A) {} fn main() {}
