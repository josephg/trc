trait A {
    type T;
}
trait B: A {
    type T;
    fn f() -> Self::T;
}
struct S;
impl S {
    fn g() -> Self::T {}
}
fn main() {}
