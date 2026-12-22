// E0407: a method that Drop does not have
struct P(i64);
impl Drop for P {
    fn drop(&mut self) {}
    fn done(&self) {}
}
fn main() {
    let _p = P(1);
}
