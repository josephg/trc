// E0271: a closure in a variable returns something else than the bound asks for
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    let f = |x: i64| x > 1;
    call(f);
}
