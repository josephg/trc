// a `block` argument cannot follow `unsafe`
macro_rules! m {
    ($b:block) => { unsafe $b };
}
fn main() {
    let _y = m!({ 1 });
}
