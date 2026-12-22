// E0120 E0210: Drop for every type
impl<T> Drop for T {
    fn drop(&mut self) {}
}
fn main() {}
