// E0034: `S::new` is in two traits
trait A {
    fn new() -> Self;
}
trait B {
    fn new() -> Self;
}
struct S;
impl A for S {
    fn new() -> S {
        S
    }
}
impl B for S {
    fn new() -> S {
        S
    }
}
fn main() {
    S::new();
}
