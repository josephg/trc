// E0432: import of a macro that has no path
mod a {
    macro_rules! m {
        () => { 1 };
    }
    pub fn f() -> i64 {
        m!()
    }
}
use a::m;
fn main() {
    a::f();
    m!();
}
