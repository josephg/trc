// a call where a pattern belongs
fn f() -> i64 {
    1
}
macro_rules! m {
    () => { 1 + 1 };
}
fn main() {
    match f() {
        m!() => {}
        _ => {}
    }
}
