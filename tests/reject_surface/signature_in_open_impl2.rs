struct S<T: ?Sized>(Box<T>);
impl<T: ?Sized> Iterator for S<T> {
    type Item = Box<T>;
    fn next(&mut self) -> Option<T> {
        None
    }
}
fn main() {}
