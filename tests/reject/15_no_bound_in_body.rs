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
fn g<T>(t: T) -> u32 {
    t.f()
}
fn main() {}
