// The supertrait of `Callback<T>` says of `T::V` that `Output` is `()`, so `T` has to be `Has` wherever there is an
// object of it.
trait Has {
    type V;
}
trait Callback<T: Has>: Fn(&T::V) {}
trait Deeper<T: Has>: Callback<T> {}
struct Bar<T> {
    callback: Box<dyn Callback<T>>, //~ ERROR the trait bound `T: Has` is not satisfied
}
fn takes<T>(_: &dyn Deeper<T>) {} //~ ERROR the trait bound `T: Has` is not satisfied
fn known(_: &dyn Callback<u8>) {} //~ ERROR the trait bound `u8: Has` is not satisfied

fn main() {}
