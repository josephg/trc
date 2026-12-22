// rustc: error[E0277]: the trait bound `u8: Show` is not satisfied
trait Show { fn show(&self) -> i64; } struct W<T>(T); impl<T: Show> Clone for W<T> { fn clone(&self) -> Self { loop {} } } fn d<T: Clone>(x: &T) -> T { x.clone() } fn main() { d(&W(7u8)); }
