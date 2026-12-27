// The supertrait of `Callback<T>` names `T::V`, so `T` has to be `Has` wherever there is an object of it.
trait Has {
    type V;
}
trait Callback<T: Has>: Fn(&T::V) {}
struct Bar<T> {
    callback: Box<dyn Callback<T>>, //~ ERROR the trait bound `T: Has` is not satisfied
}

fn main() {}
