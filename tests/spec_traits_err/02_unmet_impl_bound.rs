// E0277: the impl matches, but its own bound does not hold
trait Tr {
    fn m(&self) -> i64;
}
struct W<T>(T);
struct Plain;
impl<T: Tr> Tr for W<T> {
    fn m(&self) -> i64 {
        self.0.m()
    }
}
fn need<T: Tr>(t: T) -> i64 {
    t.m()
}
fn main() {
    need(W(W(Plain)));
}
