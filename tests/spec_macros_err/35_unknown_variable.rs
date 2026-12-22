// `$b` is no variable of the matcher
macro_rules! m {
    ($a:expr) => { $a + $b };
}
fn main() {
    let _x = m!(1);
}
