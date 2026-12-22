// E0277: a type with Drop does not meet `Copy`
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn f<T: Copy>(_x: T) {}
fn main() {
    f(D(1));
}
