// E0034: two bounds of a parameter have the method
trait A {
    fn m(&self) -> i64;
}
trait B {
    fn m(&self) -> i64;
}
fn f<T: A + B>(t: &T) -> i64 {
    t.m()
}
fn main() {}
