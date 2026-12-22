// E0599: a closure in a field needs parentheses to be called
struct S<F> {
    f: F,
}
fn main() {
    let s = S { f: |x: i64| x };
    s.f(1);
}
