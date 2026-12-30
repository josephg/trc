// None of these may keep the compiler busy for ever, or fill its stack.
trait Next {
    type Next: Next;
}
struct GetNext<T: Next> {
    t: T,
}
impl<T: Next> Next for GetNext<T> {
    type Next = <GetNext<T::Next> as Next>::Next; //~ ERROR
}
fn main() {}
