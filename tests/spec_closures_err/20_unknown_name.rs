// E0425: an unknown name in a closure that is never called
fn main() {
    let f = || nope + 1;
}
