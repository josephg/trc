struct S<T: ?Sized>(Box<T>);
impl<T: ?Sized> S<T> {
    fn a(&self, _: Vec<T>) {}
}
fn main() {}
