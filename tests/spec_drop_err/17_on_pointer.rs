// E0117 E0120: Drop for a raw pointer
struct P(i64);
impl Drop for *mut P {
    fn drop(&mut self) {}
}
fn main() {
    let _p = P(1);
}
