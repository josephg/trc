// E0599: a generic body can do only what the bounds allow
struct S<T> {
    v: T,
}
impl<T> Drop for S<T> {
    fn drop(&mut self) {
        self.v.num();
    }
}
fn main() {
    let _s = S { v: 1 };
}
