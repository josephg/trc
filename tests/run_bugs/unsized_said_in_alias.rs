// An alias says `?Sized` of its own parameter: that is nothing about the traits, impls and types that name it.
use std::marker::PhantomData;
type Boxed<T: ?Sized> = Box<T>;
type Sent<T>
where
    T: ?Sized,
= PhantomData<T>;
trait Gives<T> {
    fn give(&self) -> T;
}
trait Named: Gives<Boxed<str>> + Gives<Sent<Self>> {
    fn name(&self) -> String {
        let name: Box<str> = self.give();
        name.into_string()
    }
}
struct Held<T, U>(T, U);
impl<T: Copy> Held<T, Boxed<str>> {
    fn first(&self) -> T {
        self.0
    }
}
struct Seven;
impl Gives<Boxed<str>> for Seven {
    fn give(&self) -> Box<str> {
        "seven".into()
    }
}
impl Gives<Sent<Seven>> for Seven {
    fn give(&self) -> Sent<Seven> {
        PhantomData
    }
}
impl Named for Seven {}
fn main() {
    println!("{} {}", Seven.name(), Held(7, Boxed::<str>::from("a")).first());
}
