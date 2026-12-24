// A closure behind `&` has to be `Fn`: told at the closure, not where it is given on.
fn takes(mut f: impl FnMut()) {
    f();
}
fn main() {
    let mut n = 0;
    let count = || { //~ ERROR
        n += 1;
    };
    takes(&count);
}
