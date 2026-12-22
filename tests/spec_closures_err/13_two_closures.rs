// E0308: two closures with captures have different types, though they look the same
fn main() {
    let k = 1i64;
    let mut f = |x: i64| x + k;
    f = |x: i64| x + k;
    f(1);
}
