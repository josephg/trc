// flags: --edition 2021
macro_rules! documented { ($n:ident) => { #[doc = $crate::docs!($n)] fn $n() {} } } //~ ERROR cannot find `docs` in `$crate`
#[macro_export]
macro_rules! text { () => { "text" } }
#[doc = crate::text!()]
fn other() {}
documented!(nine);
fn main() {
    nine();
    other();
}
