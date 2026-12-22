// an expression where a type belongs
macro_rules! m {
    () => { 1 + 1 };
}
fn f(_x: m!()) {}
fn main() {}
