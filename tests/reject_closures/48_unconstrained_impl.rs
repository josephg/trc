trait T {}
impl<A, F: Fn(A)> T for F {}
fn main() {}
