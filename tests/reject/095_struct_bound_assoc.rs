trait B {}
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
impl B for u16 {}
struct W<T: B>(T);
trait D {
    type X;
}
impl D for u8 {
    type X = W<u8>;
}
fn main() {}
