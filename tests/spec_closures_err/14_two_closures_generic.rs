// E0308: one type parameter cannot stand for two closures with captures
fn pick<F>(a: F, b: F) -> F {
    a
}
fn main() {
    let k = 1i64;
    pick(|| k, || k)();
}
