// E0425: a macro does not see the locals at its call
macro_rules! m {
    () => { x + 1 };
}
fn main() {
    let x = 1;
    let _y: i64 = m!() + x;
}
