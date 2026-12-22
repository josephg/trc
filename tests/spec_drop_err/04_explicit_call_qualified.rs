// E0040: nor by a qualified path
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let mut d = D(1);
    <D as Drop>::drop(&mut d);
}
