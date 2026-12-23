trait A {} trait Id {} impl Id for u32 {}
impl<F: Fn() -> R, R: Id> A for F {}
fn b() -> impl Copy { 0u32 }
fn g<T: A>(t: T) {}
fn main() { g(b); }
