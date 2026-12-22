// one name bound twice in a matcher
macro_rules! m {
    ($a:expr, $a:expr) => { $a };
}
fn main() {}
