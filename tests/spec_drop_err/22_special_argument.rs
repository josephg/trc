// E0366: a Drop impl for one instantiation only
struct S<T> {
    v: T,
}
impl Drop for S<i64> {
    fn drop(&mut self) {}
}
fn main() {
    let _s = S { v: 1i64 };
}
