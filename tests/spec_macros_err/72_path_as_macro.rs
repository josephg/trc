// nor name the macro of a call
macro_rules! one {
    () => { 1 };
}
fn one() {}
macro_rules! m {
    ($p:path) => { $p!() };
}
fn main() {
    let _x = m!(one);
}
