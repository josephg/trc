// E0618: a value is called whose type parameter has no Fn bound
fn call<F>(f: F) {
    f();
}
fn main() {
    call(|| ());
}
