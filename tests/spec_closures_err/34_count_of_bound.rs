// E0057: a value of parameter type is called with too many arguments
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1, 2)
}
fn main() {}
