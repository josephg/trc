// E0282: nothing fixes the result of a closure
fn main() {
    let f = || [];
    f();
}
