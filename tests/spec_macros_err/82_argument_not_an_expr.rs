// `let` starts no `expr`; it does not matter that the macro ignores the argument
macro_rules! m {
    ($a:expr) => { 1 };
}
fn main() {
    let _x = m!(let);
}
