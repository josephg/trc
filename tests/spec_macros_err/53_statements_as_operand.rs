// statements are no operand without braces of their own
macro_rules! m {
    ($a:expr) => {
        let x = $a;
        x + x
    };
}
fn main() {
    let _x: i64 = m!(1);
}
