// a `path` argument cannot start a struct literal
struct S;
macro_rules! m {
    ($p:path) => { $p {} };
}
fn main() {
    let _x = m!(S);
}
