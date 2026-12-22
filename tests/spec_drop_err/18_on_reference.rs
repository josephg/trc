// E0120: Drop for a reference to a local type
struct P(i64);
impl<'a> Drop for &'a mut P {
    fn drop(&mut self) {}
}
fn main() {
    let _p = &mut P(1);
}
