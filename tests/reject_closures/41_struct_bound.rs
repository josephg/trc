struct S<F: Fn() -> i64>(F);
fn main() {
    let s = S(|| true);
}
