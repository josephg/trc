// E0040: nor by a path through the type
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut d = D(1);
    D::drop(&mut d);
}
