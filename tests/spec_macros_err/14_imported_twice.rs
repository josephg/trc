// E0252: two imports of one macro name
mod a {
    macro_rules! m {
        () => { 1 };
    }
    pub(crate) use m;
}
mod b {
    macro_rules! m {
        () => { 2 };
    }
    pub(crate) use m;
}
use a::m;
use b::m;
fn main() {
    m!();
}
