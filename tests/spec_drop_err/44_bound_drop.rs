// E0277: `T: Drop` asks for an impl
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn f<T: Drop>(_x: T) {}
fn main() {
    f(D(1));
    f(1i64);
}
