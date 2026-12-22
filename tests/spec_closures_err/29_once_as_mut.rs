// E0525: a closure that moves a captured variable out is only FnOnce
struct S(i64);
fn eat(s: S) {}
fn call<F: FnMut()>(mut f: F) {
    f();
}
fn main() {
    let s = S(1);
    let f = || eat(s);
    call(f);
}
