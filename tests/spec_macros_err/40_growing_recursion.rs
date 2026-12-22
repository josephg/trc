// the same with more tokens each time
macro_rules! m {
    ($($a:tt)*) => { m!($($a)* 1) };
}
fn main() {
    m!();
}
