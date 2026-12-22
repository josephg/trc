// `-` may not separate `expr`s
macro_rules! m {
    ($($a:expr)-*) => {};
}
fn main() {}
