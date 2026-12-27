// `Q<T>` is `A` only if `T` has a size.
trait A {
    type Of: ?Sized;
}
trait B: A {}
struct Q<T: ?Sized>(Box<T>);
impl<T> A for Q<T> {
    type Of = T;
}
impl<T: ?Sized> B for Q<T> {}
fn main() {}
