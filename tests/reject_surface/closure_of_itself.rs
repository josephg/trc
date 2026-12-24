fn g<F: FnOnce(Option<F>)>(_: F) {}
fn main() {
    g(|_| {}); //~ ERROR closure/coroutine type that references itself
}
