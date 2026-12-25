//! Two traits whose impls ask for each other, each time with a larger type.
trait B {} trait C {}
impl<T> B for T where Box<T>: C {} impl<T> C for T where Box<T>: B {} //~ ERROR overflow evaluating the requirement
fn main() {}
