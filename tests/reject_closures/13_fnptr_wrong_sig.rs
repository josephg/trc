fn a(x: i32) -> i32 {
    x
}
fn main() {
    let f: fn(i64) -> i64 = a;
}
