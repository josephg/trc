trait B {}
struct W<T: B>(T);
impl<T> W<T> {
    fn f(&self) {}
}
fn main() {}
