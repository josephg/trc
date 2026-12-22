// E0308: a fn item becomes a pointer of another signature
fn g(x: u8) -> i64 {
    1
}
fn main() {
    let f: fn(i64) -> i64 = g;
    f(1);
}
