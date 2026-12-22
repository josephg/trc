// two variables in one repetition with 2 and 3 matches
macro_rules! m {
    ($($a:expr),*; $($b:expr),*) => { 0 $(+ $a * $b)* };
}
fn main() {
    let _x = m!(1, 2; 3, 4, 5);
}
