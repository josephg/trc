extern "C" fn f() {}
fn is<F: Fn()>(_: F) {}
fn main() {
    is(f); //~ ERROR
}
