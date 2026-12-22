// E0609: the body is checked, used or not
struct P(i64);
impl Drop for P {
    fn drop(&mut self) {
        self.n = 0;
    }
}
fn main() {}
