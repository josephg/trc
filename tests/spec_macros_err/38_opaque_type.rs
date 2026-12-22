// nor a `ty` an identifier
macro_rules! inner {
    ($a:ident) => { 1 };
}
macro_rules! outer {
    ($a:ty) => { inner!($a) };
}
fn main() {
    let _x = outer!(u8);
}
