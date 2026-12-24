struct G<T: ?Sized>(*const T);
impl<T> Drop for G<T> { //~ ERROR
    fn drop(&mut self) {}
}
fn main() {}
