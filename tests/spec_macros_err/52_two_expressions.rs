// an operand can be one expression only
macro_rules! m {
    ($a:expr, $b:expr) => { $a $b };
}
fn main() {
    let _x: i64 = m!(1, 2);
}
