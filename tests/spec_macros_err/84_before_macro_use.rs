// `#[macro_use]` does not reach what stands before the module
fn f() -> i64 {
    m!()
}
#[macro_use]
mod a {
    macro_rules! m {
        () => { 1 };
    }
}
fn main() {
    f();
    m!();
}
