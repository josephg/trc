trait P<T> {}
trait H {
    type B<U: ?Sized>: P<U>;
}
fn main() {}
