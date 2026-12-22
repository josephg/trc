// what may follow counts also behind something optional
macro_rules! m {
    ($a:expr $(, $b:expr)? - $c:expr) => {};
}
fn main() {}
