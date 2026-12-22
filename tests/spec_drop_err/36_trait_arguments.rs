// E0107: Drop has no parameters
struct P(i64);
impl Drop<i64> for P {
    fn drop(&mut self) {}
}
fn main() {
    let _p = P(1);
}
