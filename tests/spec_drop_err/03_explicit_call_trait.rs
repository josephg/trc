// E0040: nor through the trait
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut d = D(1);
    Drop::drop(&mut d);
}
