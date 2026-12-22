// `_` is no `ident`
macro_rules! m {
    ($a:ident) => { let $a = 1; };
}
fn main() {
    m!(_);
}
