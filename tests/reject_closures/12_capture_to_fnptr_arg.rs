fn go(f: fn() -> i64) -> i64 {
    f()
}
fn main() {
    let k = 1i64;
    go(move || k);
}
