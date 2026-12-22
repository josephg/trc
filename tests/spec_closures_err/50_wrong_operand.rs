// E0308: the type that a closure's parameter got from its bound does not fit a call in its body
fn call<F: Fn(u8) -> i64>(f: F) -> i64 {
    f(1)
}
fn g(x: i64) -> i64 {
    x
}
fn main() {
    call(|x| g(x));
}
