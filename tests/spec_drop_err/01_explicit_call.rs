// E0040: `drop` cannot be called
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut d = D(1);
    d.drop();
}
