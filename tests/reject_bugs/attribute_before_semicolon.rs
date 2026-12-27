// flags: --edition 2021
macro_rules! empty { ($s:stmt) => { #[allow(unused)] $s; } }
macro_rules! alone { () => { { #[inline] ; } } } //~ ERROR expected statement after outer attribute
fn main() {
    empty!(;);
    alone!();
}
