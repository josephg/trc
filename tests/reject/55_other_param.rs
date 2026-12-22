trait A {
    fn f(&self) -> u32;
}
struct S;
struct R;
impl A for S {
    fn f(&self) -> u32 {
        1
    }
}
fn g<T: A, U>(t: T, u: U) {
    u.f();
}
fn main() {}
