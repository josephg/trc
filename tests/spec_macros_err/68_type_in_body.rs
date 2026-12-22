// E0308: a type error in the expansion
macro_rules! m {
    ($a:expr) => { let _y: u8 = $a; };
}
fn main() {
    let x: i64 = 1;
    m!(x);
}
