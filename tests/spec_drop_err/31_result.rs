// E0053: `drop` with a result
struct P(i64);
impl Drop for P {
    fn drop(&mut self) -> i64 {
        self.0
    }
}
fn main() {
    let _p = P(1);
}
