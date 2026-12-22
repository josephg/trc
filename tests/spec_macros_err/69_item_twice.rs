// E0428: two calls that make the same item; items are not hygienic
macro_rules! m {
    () => { fn f() {} };
}
m!();
m!();
fn main() {}
