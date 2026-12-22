trait A {
    type T;
    fn f(&self) -> Self::T;
}
struct S;
struct R;
impl A for S {
    type T = u8;
    fn f(&self) -> u8 {
        1
    }
}
fn g<X: A, Y: A>(x: X, y: Y) -> X::T {
    y.f()
}
fn main() {}
