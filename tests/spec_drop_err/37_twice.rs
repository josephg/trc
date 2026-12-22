// E0119: two Drop impls
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let _d = D(1);
}
