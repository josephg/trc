fn a(x: i32) -> i32 {
    x
}
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(a);
}
