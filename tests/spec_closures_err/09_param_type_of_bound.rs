// E0631: the annotated parameter is not the one of the bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(|x: u8| 1);
}
