// E0659: nor one written by hand in an outer scope
macro_rules! one {
    () => { 1 };
}
macro_rules! make {
    ($n:ident, $e:expr) => {
        macro_rules! $n {
            () => { $e };
        }
    };
}
fn main() {
    make!(one, 2);
    let _x = one!();
}
