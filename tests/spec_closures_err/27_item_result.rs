// E0271: a fn item has another result than the bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn g(x: i64) -> bool {
    true
}
fn main() {
    call(g);
}
