// `-` may not follow `path`
macro_rules! m {
    ($a:path -) => {};
}
fn main() {}
