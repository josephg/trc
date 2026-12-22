trait A {}
struct S<T>(T);
impl<T> A for S<T> {}
impl<U> A for S<U> {}
fn main() {}
