struct T(i64);
fn call<F: FnMut()>(mut f: F) {
    f()
}
fn eat(_t: T) {}
fn main() {
    let t = T(1);
    call(|| eat(t));
}
