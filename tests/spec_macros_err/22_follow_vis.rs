// `=` may not follow `vis`
macro_rules! m {
    ($a:vis =) => {};
}
fn main() {}
