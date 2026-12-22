// E0437: an associated type that Drop does not have
struct P(i64);
impl Drop for P {
    type T = i64;
    fn drop(&mut self) {}
}
fn main() {
    let _p = P(1);
}
