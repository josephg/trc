// once an `expr` has begun, a failure in it is an error, not the next arm
macro_rules! m {
    ($a:expr) => { 1 };
    (1 + ;) => { 2 };
}
fn main() {
    let _x = m!(1 + ;);
}
