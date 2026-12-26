// A unit variant has no constructor: called, its enum derefs to a fn. That is no constant, though the borrow of a
// variant with fields would be (the inventory crate).
use std::marker::PhantomData;
use std::ops::Deref;
enum Items<T> {
    _Of(PhantomData<T>),
    All,
}
impl<T: Default> Deref for Items<T> {
    type Target = fn() -> Vec<T>;
    fn deref(&self) -> &Self::Target {
        &(all::<T> as fn() -> Vec<T>)
    }
}
fn all<T: Default>() -> Vec<T> {
    vec![T::default(), T::default()]
}
use Items::All;
fn main() {
    println!("{} {:?}", All::<u8>().len(), All::<String>().into_iter().collect::<Vec<_>>());
}
