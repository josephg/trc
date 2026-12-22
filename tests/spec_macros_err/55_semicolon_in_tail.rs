// a `;` at the end of the expansion of a tail expression
macro_rules! m {
    ($a:expr) => { $a; };
}
fn f() -> i64 {
    m!(1)
}
fn main() {
    f();
}
