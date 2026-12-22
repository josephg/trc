// E0277: a number does not satisfy an Fn bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(5i64);
}
