struct S(i64);
impl S {
    fn g(&self) -> i64 {
        self.0
    }
}
fn main() {
    let f = |s| s.g();
    f(S(1));
}
