// E0050: a parameter too many
struct P(i64);
impl Drop for P {
    fn drop(&mut self, _n: i64) {}
}
fn main() {
    let _p = P(1);
}
