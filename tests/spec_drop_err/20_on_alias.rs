// E0117 E0120: an alias of a type that is not local
type N = (i64, i64);
impl Drop for N {
    fn drop(&mut self) {}
}
fn main() {
    let _n: N = (1, 2);
}
