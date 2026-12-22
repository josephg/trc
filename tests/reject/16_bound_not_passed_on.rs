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
fn g<T: A>(t: T) {}
fn h<T>(t: T) {
    g(t)
}
fn main() {}
