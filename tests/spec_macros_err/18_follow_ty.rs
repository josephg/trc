// `(` may not follow `ty`
macro_rules! m {
    ($a:ty ()) => {};
}
fn main() {}
