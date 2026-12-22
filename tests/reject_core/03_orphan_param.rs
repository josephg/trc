struct S;
impl<T> PartialEq<S> for T { fn eq(&self, _: &S) -> bool { true } }
fn main() {}
