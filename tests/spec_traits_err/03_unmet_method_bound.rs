// E0599: a method exists, but the bounds of the only impl do not hold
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
fn main() {
    W(Plain).m();
}
