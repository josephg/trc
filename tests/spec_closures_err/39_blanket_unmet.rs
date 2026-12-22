// E0599: the closure does not satisfy the bound of the blanket impl
trait Op {
    fn op(&self) -> i64;
}
impl<F: Fn(i64) -> i64> Op for F {
    fn op(&self) -> i64 {
        self(1)
    }
}
fn main() {
    let f = || 1i64;
    f.op();
}
