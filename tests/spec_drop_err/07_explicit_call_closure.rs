// E0040: nor in a closure
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut d = D(1);
    let mut f = || d.drop();
    f();
}
