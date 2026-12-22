// the call ends where the matcher wants more
macro_rules! m {
    ($a:expr, $b:expr) => { $a + $b };
}
fn main() {
    let _x = m!(1,);
}
