// E0423: a macro called like a fn
macro_rules! m {
    () => { 1 };
}
fn main() {
    let _x = m();
}
