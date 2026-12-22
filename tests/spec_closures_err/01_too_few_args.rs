// E0057: a closure is called with too few arguments
fn main() {
    let f = |a: i64, b: i64| a + b;
    f(1);
}
