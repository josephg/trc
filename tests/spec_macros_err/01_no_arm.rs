// no arm fits the tokens
macro_rules! m {
    (a) => { 1 };
    (b $x:expr) => { $x };
}
fn main() {
    let _x = m!(c);
}
