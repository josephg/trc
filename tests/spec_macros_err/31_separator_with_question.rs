// `?` takes no separator
macro_rules! m {
    ($($a:expr),?) => { 1 };
}
fn main() {}
