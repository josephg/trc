// E0034: two traits in scope have the method, for one type and at one step
trait A {
    fn m(&self) -> i64;
}
trait B {
    fn m(&self) -> i64;
}
struct S;
impl A for S {
    fn m(&self) -> i64 {
        1
    }
}
impl B for S {
    fn m(&self) -> i64 {
        2
    }
}
fn main() {
    S.m();
}
