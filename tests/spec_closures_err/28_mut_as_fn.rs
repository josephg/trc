// E0525: a closure that changes a captured variable is no Fn
fn call<F: Fn()>(f: F) {
    f();
}
fn main() {
    let mut n = 0i64;
    let f = || n += 1;
    call(f);
}
