// E0425: names in an argument are resolved only where it is used: here it is
macro_rules! m {
    (skip $a:expr) => { 1 };
    ($a:expr) => { $a };
}
fn main() {
    let _x = m!(skip nowhere);
    let _y: i64 = m!(nowhere);
}
