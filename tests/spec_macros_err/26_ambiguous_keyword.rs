// `pub` fits `$(pub)?` and `ident`
macro_rules! m {
    ($(pub)? $a:ident) => { 1 };
}
fn main() {
    let _x = m!(pub a);
}
