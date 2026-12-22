// E0117 E0120: Drop for a tuple
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
impl Drop for (D, D) {
    fn drop(&mut self) {}
}
fn main() {
    let _t = (D(1), D(2));
}
