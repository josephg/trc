// A fn type may say that it returns what has no size, but nobody can call that.
use std::fmt::Debug;
fn param(f: impl Fn() -> dyn Debug) {
    f(); //~ ERROR
}
fn pointer(f: fn() -> dyn Debug) {
    let _ = f(); //~ ERROR
}
fn object(f: &mut dyn FnMut() -> [u8]) {
    f(); //~ ERROR
}
fn boxed(f: Box<dyn FnOnce() -> str>) {
    f(); //~ ERROR
}
fn take<F: Fn() -> dyn ToString>(_: F) {}
fn give(f: fn() -> dyn ToString) {
    take(f); //~ ERROR
}
fn main() {}
