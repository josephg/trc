// E0424: there is no `self` to capture in an associated fn
struct S(i64);
impl S {
    fn new() -> i64 {
        let f = || self.0;
        f()
    }
}
fn main() {}
