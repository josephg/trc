// Instances that pass on closures of ever new types are rejected at the recursion limit (no error code)
fn go<F: Fn(i64) -> i64>(n: i64, f: F) -> i64 {
    if n == 0 {
        return f(0);
    }
    go(n - 1, |x| f(x) + 1)
}
fn main() {
    go(3, |x| x);
}
