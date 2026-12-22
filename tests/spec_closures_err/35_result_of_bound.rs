// E0308: the result that the bound gives does not fit
fn call<F: Fn(i64) -> bool>(f: F) -> i64 {
    f(1)
}
fn main() {}
