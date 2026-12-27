type Boxed<T: ?Sized> = Box<T>;
struct Held<T, U>(T, U);
impl<T> Held<T, Boxed<str>> {
    fn of(_: &Self) {}
}
struct Pair<T>(Boxed<str>, T);
fn first<T>(_: &Boxed<str>, _: &T) {}
fn in_call(boxed: &Boxed<str>) {
    first::<str>(boxed, "b"); //~ ERROR
}
fn in_type() {
    let _: &Pair<str>; //~ ERROR
}
fn in_impl() {
    Held::<str, Box<str>>::of; //~ ERROR
}
fn main() {}
