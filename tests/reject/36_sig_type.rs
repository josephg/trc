trait A {
    fn f(&self, x: u32);
}
struct S;
impl A for S {
    fn f(&self, x: u64) {}
}
fn main() {}
