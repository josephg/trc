// `+` may not follow `expr`
macro_rules! m {
    ($a:expr +) => {};
}
fn main() {}
