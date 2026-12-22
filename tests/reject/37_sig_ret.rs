trait A {
    fn f(&self) -> Self;
}
struct S;
impl A for S {
    fn f(&self) -> u8 {
        1
    }
}
fn main() {}
