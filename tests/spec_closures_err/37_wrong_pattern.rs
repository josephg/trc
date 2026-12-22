// E0308: the pattern of a parameter does not fit the bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(|(a, b)| 1);
}
