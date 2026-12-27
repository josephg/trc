// As in reject_bugs/object_of_unmet_supertrait.rs, but only a body names the object.
trait Has {
    type V;
}
trait Callback<T: Has>: Fn(&T::V) {}
fn f<T>() {
    let _none: Option<Box<dyn Callback<T>>> = None; //~ ERROR the trait bound `T: Has` is not satisfied
}

fn main() {}
