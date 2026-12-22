// E0366: for some arguments only
struct S<T> {
    v: T,
}
impl<T> Drop for S<(T, u8)> {
    fn drop(&mut self) {}
}
fn main() {
    let _s = S { v: (1, 2u8) };
}
