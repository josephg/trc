struct T(i64);
fn call<F: Fn() -> T>(f: F) -> T {
    f()
}
fn main() {
    let t = T(1);
    call(move || t);
}
