// E0117 E0120: Drop for an array
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
impl Drop for [D; 2] {
    fn drop(&mut self) {}
}
fn main() {
    let _t = [D(1), D(2)];
}
