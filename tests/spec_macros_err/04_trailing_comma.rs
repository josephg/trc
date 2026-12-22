// a trailing comma has to be allowed by the matcher
macro_rules! m {
    ($($a:expr),*) => { 0 $(+ $a)* };
}
fn main() {
    let _x = m!(1, 2,);
}
