// E0053: `&self` in place of `&mut self`
struct P(i64);
impl Drop for P {
    fn drop(&self) {}
}
fn main() {
    let _p = P(1);
}
