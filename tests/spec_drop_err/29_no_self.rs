// E0186: `drop` without `self`
struct P(i64);
impl Drop for P {
    fn drop() {}
}
fn main() {
    let _p = P(1);
}
