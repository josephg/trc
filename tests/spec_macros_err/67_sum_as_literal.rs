// a sum is no `literal`
macro_rules! m {
    ($a:literal) => { $a };
}
fn main() {
    let _x = m!(1 + 1);
}
