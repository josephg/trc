// nor an `expr`, in edition 2021
macro_rules! m {
    ($a:expr) => { $a = 1 };
}
fn main() {
    let mut _x = 0;
    m!(_);
}
