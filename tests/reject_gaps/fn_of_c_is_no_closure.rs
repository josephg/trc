fn call<F: Fn()>(f: F) {
    f()
}

extern "C" fn g() {}

fn main() {
    call(g); //~ ERROR
}
