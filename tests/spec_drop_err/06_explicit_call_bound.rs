// E0040: nor on a value of a type parameter
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn f<T: Drop>(mut x: T) {
    x.drop();
}
fn main() {
    f(D(1));
}
