// E0424: `self` follows the same rule
macro_rules! m {
    () => { self.a };
}
struct S {
    a: i64,
}
impl S {
    fn f(&self) -> i64 {
        m!()
    }
}
fn main() {
    S { a: 1 }.f();
}
