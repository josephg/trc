// E0599: no Drop impl, so no method either
struct P {
    d: D,
}
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut p = P { d: D(1) };
    p.drop();
}
