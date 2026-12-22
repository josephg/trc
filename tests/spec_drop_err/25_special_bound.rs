// E0367: a bound that the type does not have
struct S<T> {
    v: T,
}
impl<T: Copy> Drop for S<T> {
    fn drop(&mut self) {}
}
fn main() {
    let _s = S { v: 1 };
}
