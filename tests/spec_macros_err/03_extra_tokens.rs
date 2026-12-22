// tokens left over after the matcher
macro_rules! m {
    ($a:expr) => { $a };
}
fn main() {
    let _x = m!(1, 2);
}
