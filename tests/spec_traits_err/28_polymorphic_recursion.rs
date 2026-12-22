// (none): each instance calls a larger one; must end at a limit. rustc: "reached the recursion limit while instantiating"
trait Tr {
    fn m(&self, n: i64) -> i64;
}
struct W<T>(T);
impl Tr for u8 {
    fn m(&self, n: i64) -> i64 {
        n
    }
}
impl<T: Tr> Tr for W<T> {
    fn m(&self, n: i64) -> i64 {
        self.0.m(n)
    }
}
fn grow<T: Tr>(t: T, n: i64) -> i64 {
    if n == 0 {
        return t.m(n);
    }
    grow(W(t), n - 1)
}
fn main() {
    grow(1u8, 3);
}
