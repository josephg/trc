// E0040: nor on a generic type
struct S<T> {
    v: T,
}
impl<T> Drop for S<T> {
    fn drop(&mut self) {}
}
fn f<T>(s: &mut S<T>) {
    s.drop();
}
fn main() {
    f(&mut S { v: 1 });
}
