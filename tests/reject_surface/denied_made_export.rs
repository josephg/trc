macro_rules! make { () => { #[macro_export] macro_rules! made { () => { 1 } } } }
make!();
fn main() {
    let _ = made!();
    let _ = crate::made!(); //~ ERROR
}
