// E0425: also when it is declared in the same block
macro_rules! m {
    () => { let x = 1; };
}
fn main() {
    m!();
    let _y: i64 = x;
}
