// textual scope starts at the definition
fn f() -> i64 {
    m!()
}
macro_rules! m {
    () => { 1 };
}
fn main() {
    f();
    m!();
}
