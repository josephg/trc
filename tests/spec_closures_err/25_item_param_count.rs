// E0593: a fn item has more parameters than the bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn g(x: i64, y: i64) -> i64 {
    x + y
}
fn main() {
    call(g);
}
