trait A {
    fn m(&self);
    fn new() -> Self;
}
impl A for u8 {
    fn m(&self) {}
    fn new() -> u8 {
        1
    }
}
fn main() {
    let x = A::new();
    x.m();
}
