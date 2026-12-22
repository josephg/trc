// After an annotated result type the body must be a block
fn main() {
    let f = |x: i64| -> i64 x + 1;
    f(1);
}
