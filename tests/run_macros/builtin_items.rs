// Macros of the compiler as items.
#![feature(rustc_attrs, decl_macro)]
mod mine {
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! line { () => { /* built in */ }; }
    #[rustc_builtin_macro]
    pub macro stringify($($t:tt)*) { /* built in */ }
    #[rustc_builtin_macro]
    pub macro concat($($e:expr),* $(,)?) {}
}
use mine::stringify as text;
fn main() {
    assert!(crate::line!() == 14);
    assert!(text!(a + b).len() == 5 && mine::concat!("a", 1, true).len() == 6);
}
