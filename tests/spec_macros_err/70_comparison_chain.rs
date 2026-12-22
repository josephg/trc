// `a < b == c` stays an error when `a < b` is an argument
macro_rules! m {
    ($a:expr, $b:expr) => { $a == $b };
}
fn main() {
    let _x = m!(1 < 2, true);
}
