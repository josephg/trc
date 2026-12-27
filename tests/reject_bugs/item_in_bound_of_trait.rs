// A type that a bound names as an item of a trait needs that trait, also in the bounds of traits and impls.
trait Has {
    type Item;
}
trait Takes<T: ?Sized> {}
trait InWhere //~ ERROR the trait bound `(): Has` is not satisfied
where
    Self: Takes<<() as Has>::Item>,
{
}
trait OfParameter<T>: Takes<Vec<<T as Has>::Item>> {} //~ ERROR the trait bound `T: Has` is not satisfied
impl<T: Takes<<u8 as Has>::Item>> Takes<u8> for Option<T> {} //~ ERROR the trait bound `u8: Has` is not satisfied
trait Right<T: Has>: Takes<T::Item> + Has
where
    Self: Takes<Self::Item>,
{
}
impl Has for i8 {
    type Item = u8;
}
trait AlsoRight: Takes<<i8 as Has>::Item> {}
impl<T: Has + Takes<<T as Has>::Item>> Takes<i8> for Vec<T> {}
fn main() {}
