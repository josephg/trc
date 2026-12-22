// E0277: a type with Drop is not Clone by itself
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn f<T: Clone>(_x: T) {}
fn main() {
    f(D(1));
}
