trait A {
    fn f() -> u32;
}
struct S;
impl A for S {
    fn f() -> u32 {
        1
    }
}
fn main() {
    A::f();
}
