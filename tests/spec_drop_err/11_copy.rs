// E0184: Copy and Drop exclude each other
#[derive(Clone, Copy)]
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let _d = D(1);
}
