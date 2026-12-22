// E0308: the body has another type than the bound asks for
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn main() {
    call(|x| x > 1);
}
