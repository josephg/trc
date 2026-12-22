// without #[macro_use], a macro ends with its module
mod a {
    macro_rules! m {
        () => { 1 };
    }
    pub fn f() -> i64 {
        m!()
    }
}
fn main() {
    a::f();
    m!();
}
