// E0308: a value at the end of `drop`
struct P(i64);
impl Drop for P {
    fn drop(&mut self) {
        self.0
    }
}
fn main() {
    let _p = P(1);
}
