trait B {}
trait A {
    fn f<T: B>(&self, t: T) {}
}
struct S;
impl A for S {}
fn main() {
    S.f(1u8);
}
