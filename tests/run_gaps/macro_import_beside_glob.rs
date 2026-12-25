// A name that a module has from a glob and from an import that a macro has written: what the glob shows can be exported.
mod api {
    mod inner { pub struct S(pub u8); pub fn f() -> u8 { 7 } }
    macro_rules! private { ($n:ident) => { #[allow(unused_imports)] use inner::$n; } }
    pub use inner::*;
    private!(S);
    private!(f);
    pub use S as Shown;
    pub use f as shown;
}
fn main() { println!("{} {}", api::Shown(3).0, api::shown()); }
