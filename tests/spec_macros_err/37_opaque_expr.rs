// an `expr` passed on does not match a literal any more
macro_rules! inner {
    (1) => { 1 };
}
macro_rules! outer {
    ($a:expr) => { inner!($a) };
}
fn main() {
    let _x = outer!(1);
}
