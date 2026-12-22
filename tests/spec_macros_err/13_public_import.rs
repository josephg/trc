// E0364: a macro without #[macro_export] cannot be `pub`
mod a {
    macro_rules! m {
        () => { 1 };
    }
    pub use m;
}
fn main() {
    a::m!();
}
