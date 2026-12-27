type Boxed<T: ?Sized> = Box<T>;
struct Held<T, U>(T, U);
impl<T> Held<T, Boxed<str>> {
    fn of(_: &Self) {}
}
struct Pair<T>(Boxed<str>, T);
fn first<T>(_: &Boxed<str>, _: &T) {}
fn main() {
    let boxed: Box<str> = "a".into();
    first::<str>(&boxed, "b"); //~ ERROR
    let _: &Pair<str>; //~ ERROR
    Held::<str, Box<str>>::of; //~ ERROR
}
