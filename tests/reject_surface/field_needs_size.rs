// `Q<T>` is `A` only if `T` has a size.
trait A {
    type Of: ?Sized;
}
trait B: A {}
struct Q<T: ?Sized>(Box<T>);
impl<T> A for Q<T> {
    type Of = T;
}
struct Wants<T: A>(T);
struct Holds<T: ?Sized>(Wants<Q<T>>);
fn main() {}
