// E0433: a macro has no path unless exported or imported
macro_rules! m {
    () => { 1 };
}
fn main() {
    let _x = crate::m!();
}
