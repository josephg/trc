// What an impl says that an associated type is may have no size, for any parameter.
trait Field {
    type Type: ?Sized;
}
struct Of<T>(T);
impl<T> Field for Of<T> {
    type Type = [T];
}
struct Holds<T>(Vec<<Of<T> as Field>::Type>); //~ ERROR
fn main() {}
