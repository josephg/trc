// a variable of a repetition used outside of one
macro_rules! m {
    ($($a:expr),*) => { $a };
}
fn main() {
    let _x = m!(1);
}
