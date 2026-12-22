// E0184: the same for a generic type
#[derive(Clone, Copy)]
struct S<T> {
    v: T,
}
impl<T> Drop for S<T> {
    fn drop(&mut self) {}
}
fn main() {
    let _s = S { v: 1u8 };
}
