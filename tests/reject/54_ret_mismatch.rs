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
fn main() {
    let x: u64 = S.f();
}
