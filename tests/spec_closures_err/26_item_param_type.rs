// E0631: a fn item has a parameter of another type than the bound
fn call<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(1)
}
fn g(x: u8) -> i64 {
    1
}
fn main() {
    call(g);
}
