// E0593: the bound has one parameter, the closure two
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(|x, y| x);
}
