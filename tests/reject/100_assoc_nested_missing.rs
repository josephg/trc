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
fn g<X: A>(x: X) -> <X::T as A>::T {
    loop {}
}
fn main() {}
