// rustc: error[E0277]: the trait bound `T: X` is not satisfied
#[derive(Copy)] struct D<T>(T); trait X {} impl<T: X> Clone for D<T> { fn clone(&self) -> Self { loop {} } }
