// E0659: a macro made by a macro may not shadow one made by another call
macro_rules! make {
    ($n:ident, $e:expr) => {
        macro_rules! $n {
            () => { $e };
        }
    };
}
make!(one, 1);
make!(one, 2);
fn main() {
    let _x = one!();
}
