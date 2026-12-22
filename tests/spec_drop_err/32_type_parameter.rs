// E0049: `drop` with a type parameter
struct P(i64);
impl Drop for P {
    fn drop<T>(&mut self) {}
}
fn main() {
    let _p = P(1);
}
