// a repetition without a variable that repeats
macro_rules! m {
    ($a:expr) => { 0 $(+ $a)* };
}
fn main() {
    let _x = m!(1);
}
