// E0040: `drop` is not a value either
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let f = D::drop;
    f(&mut D(1));
}
