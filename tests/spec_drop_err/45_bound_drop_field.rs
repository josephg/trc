// E0277: a field with Drop is not enough
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
struct P {
    d: D,
}
fn f<T: Drop>(_x: T) {}
fn main() {
    f(P { d: D(1) });
}
