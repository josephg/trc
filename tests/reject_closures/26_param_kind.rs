fn g<F: Fn()>(f: F) {
    f()
}
fn f<F: FnMut()>(t: F) {
    g(t);
}
fn main() {
    f(|| {});
}
