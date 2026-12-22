// E0117 E0120: Drop for a primitive type
impl Drop for i64 {
    fn drop(&mut self) {}
}
fn main() {}
