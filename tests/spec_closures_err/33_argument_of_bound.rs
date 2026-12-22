// E0308: a value of parameter type is called with an argument that its bound does not take
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(true)
}
fn main() {}
